//! Tests of eligibility, score, tags and ranking.

use crate::*;
use artha_core::prelude::*;
use artha_core::samples;
use proptest::prelude::*;

type Change = Box<dyn Fn(&mut FeatureSet)>;

fn universe(n: u32) -> Universe {
    let mut u = samples::universe();
    let template = u.symbols[1].clone();
    u.symbols.truncate(1);
    for i in 1..n {
        u.symbols.push(SymbolInfo {
            id: SymbolId(i),
            ticker: format!("ZS{i:03}"),
            ..template.clone()
        });
    }
    u
}

/// An eligible mid-session symbol whose every score input is present.
fn good(id: u32) -> FeatureSet {
    let mut fs = samples::feature_set();
    fs.symbol = SymbolId(id);
    let i = &mut fs.intraday;
    i.last = Some(50.0);
    i.minute_of_session = Some(60);
    i.rvol_tod = Some(2.5); // norm 0.5
    i.ret_open = Some(0.03); // 1.5 sigma → norm 0.5
    i.gap_pct = Some(0.035); // 1.75 sigma → norm 0.5
    i.efficiency_30m = Some(0.45); // norm 0.5
    i.spread_bps = Some(5.0);
    let d = &mut fs.daily;
    d.atr_pct = Some(0.0375); // norm 0.5
    d.dollar_adv20 = Some(10f64.powf(7.6)); // norm 0.5
    d.dist_high20 = Some(-0.10);
    fs
}

fn vol() -> VolForecast {
    samples::vol() // sigma_day 0.02
}

fn input<'a>(fs: &'a FeatureSet, v: &'a VolForecast) -> ScanInput<'a> {
    ScanInput {
        features: fs,
        vol: Some(v),
        pump: None,
        recent_catalyst: false,
        held: false,
    }
}

#[test]
fn ramp_is_clamped_linear_and_can_fall() {
    assert_eq!(ramp(2.5, 1.0, 4.0), 0.5);
    assert_eq!(ramp(0.0, 1.0, 4.0), 0.0);
    assert_eq!(ramp(9.0, 1.0, 4.0), 1.0);
    assert_eq!(ramp(5.5, 10.0, 1.0), 0.5);
    assert_eq!(ramp(1.0, 2.0, 2.0), 0.0);
    assert_eq!(ramp(2.0, 2.0, 2.0), 1.0);
}

#[test]
fn good_symbol_is_eligible_with_hand_computed_score() {
    let cfg = ScreenerConfig::default();
    let (fs, v) = (good(1), vol());
    let c = evaluate(&cfg, &input(&fs, &v), &universe(2));
    assert!(c.eligible, "{:?}", c.rejections);
    assert_eq!(c.rejections, [] as [artha_core::prelude::RejectCode; 0]);
    // Six components at 0.5 with total weight 0.95, catalyst at 0 with weight 0.05:
    let expected = 100.0 * (0.95 * 0.5) / 1.0;
    assert!((c.score - expected).abs() < 1e-9, "score {}", c.score);
    assert_eq!(c.components.len(), 7);
    assert!(c.components.iter().all(|e| !e.missing));
    assert_eq!(c.components[1].key, "movement.ret_open_sigma");
}

#[test]
fn missing_components_drop_out_and_weights_renormalise() {
    let cfg = ScreenerConfig::default();
    let mut fs = good(1);
    fs.intraday.rvol_tod = None;
    fs.intraday.efficiency_30m = Some(0.7); // norm 1.0
    let v = vol();
    let c = evaluate(&cfg, &input(&fs, &v), &universe(2));
    // present: movement .2, range .15, liquidity .15, gap .1 at 0.5; structure .1 at 1; catalyst .05 at 0.
    let expected = 100.0 * (0.6 * 0.5 + 0.1) / 0.75;
    assert!((c.score - expected).abs() < 1e-9, "score {}", c.score);
    assert!(c.components[0].missing);
}

#[test]
fn catalyst_counts_fully_when_present() {
    let cfg = ScreenerConfig::default();
    let (fs, v) = (good(1), vol());
    let mut inp = input(&fs, &v);
    inp.recent_catalyst = true;
    let c = evaluate(&cfg, &inp, &universe(2));
    assert!((c.score - 100.0 * (0.475 + 0.05)).abs() < 1e-9);
    assert!(c.tags.contains(&Tag::Catalyst));
}

#[test]
fn early_session_ranks_on_gap_not_on_minutes_of_noise() {
    let cfg = ScreenerConfig::default();
    let mut fs = good(1);
    fs.intraday.minute_of_session = Some(5);
    fs.intraday.ret_open = Some(0.10); // would be 5 sigma, must be ignored
    fs.intraday.efficiency_30m = Some(0.99); // must be ignored
    let v = vol();
    let c = evaluate(&cfg, &input(&fs, &v), &universe(2));
    assert_eq!(c.components[1].key, "movement.gap_sigma");
    assert!(c.components[5].missing);
    // Movement reads the gap (1.75σ on the 0.5 → 2.5 ramp = 0.625); activity, range, liquidity and
    // gap at 0.5 (weight .65); catalyst 0 (.05); structure dropped.
    let expected = 100.0 * (0.65 * 0.5 + 0.2 * 0.625) / 0.9;
    assert!((c.score - expected).abs() < 1e-9, "score {}", c.score);
    fs.intraday.minute_of_session = Some(15);
    let later = evaluate(&cfg, &input(&fs, &v), &universe(2));
    assert_eq!(later.components[1].key, "movement.ret_open_sigma");
}

#[test]
fn sigma_falls_back_to_daily_ewma() {
    let cfg = ScreenerConfig::default();
    let mut fs = good(1);
    fs.daily.ewma_vol = Some(0.02 * 252f64.sqrt());
    let v = vol();
    let with = evaluate(&cfg, &input(&fs, &v), &universe(2));
    let inp = ScanInput {
        vol: None,
        ..input(&fs, &v)
    };
    let without = evaluate(&cfg, &inp, &universe(2));
    assert!((with.score - without.score).abs() < 1e-9);
    assert_eq!(without.components[1].note.as_deref(), Some("daily.ewma_vol"));
    fs.daily.ewma_vol = None;
    let none = evaluate(
        &cfg,
        &ScanInput {
            vol: None,
            ..input(&fs, &v)
        },
        &universe(2),
    );
    assert!(none.components[1].missing && none.components[4].missing);
}

/// Every rejection code is reachable, alone, from a good symbol with one change.
#[test]
fn every_rejection_code_is_reachable() {
    let cfg = ScreenerConfig {
        excluded: vec!["ZS001".into()],
        ..ScreenerConfig::default()
    };
    let u = universe(3);
    let v = vol();
    let high_pump = PumpRisk {
        score: 75.0,
        confidence: 0.5,
        evidence: vec![],
    };
    let cases: Vec<(RejectCode, Change)> = vec![
        (
            RejectCode::PriceBelowMin,
            Box::new(|f| f.intraday.last = Some(4.99)),
        ),
        (
            RejectCode::PriceAboveMax,
            Box::new(|f| f.intraday.last = Some(1000.01)),
        ),
        (
            RejectCode::DollarVolumeLow,
            Box::new(|f| f.daily.dollar_adv20 = Some(4.9e6)),
        ),
        (RejectCode::AtrPctLow, Box::new(|f| f.daily.atr_pct = Some(0.011))),
        (RejectCode::AtrPctHigh, Box::new(|f| f.daily.atr_pct = Some(0.16))),
        (
            RejectCode::SpreadWide,
            Box::new(|f| f.intraday.spread_bps = Some(26.0)),
        ),
        (RejectCode::NotWarm, Box::new(|f| f.quality.warm = false)),
        (RejectCode::StaleData, Box::new(|f| f.quality.stale = true)),
        (RejectCode::Halted, Box::new(|f| f.quality.halted = true)),
        (RejectCode::Benchmark, Box::new(|f| f.symbol = SymbolId(0))),
        (RejectCode::Excluded, Box::new(|f| f.symbol = SymbolId(1))),
    ];
    for (code, change) in &cases {
        let mut fs = good(2);
        change(&mut fs);
        let c = evaluate(&cfg, &input(&fs, &v), &u);
        assert_eq!(c.rejections, vec![*code], "{code:?}");
        assert!(!c.eligible && c.rank.is_none());
    }
    let fs = good(2);
    let c = evaluate(
        &cfg,
        &ScanInput {
            pump: Some(&high_pump),
            ..input(&fs, &v)
        },
        &u,
    );
    assert_eq!(c.rejections, vec![RejectCode::PumpRisk]);
    assert!(c.tags.contains(&Tag::PumpRisk));
    assert_eq!(c.pump_risk.as_ref().map(|p| p.score), Some(75.0));
    // A symbol outside the universe is excluded rather than trusted.
    let mut ghost = good(9);
    ghost.symbol = SymbolId(9);
    assert!(
        evaluate(&cfg, &input(&ghost, &v), &u)
            .rejections
            .contains(&RejectCode::Excluded)
    );
}

#[test]
fn boundaries_pass_and_failures_accumulate_in_order() {
    let cfg = ScreenerConfig::default();
    let v = vol();
    let mut fs = good(1);
    fs.intraday.last = Some(5.0);
    fs.daily.dollar_adv20 = Some(5e6);
    fs.daily.atr_pct = Some(0.15);
    fs.intraday.spread_bps = Some(25.0);
    assert!(evaluate(&cfg, &input(&fs, &v), &universe(2)).eligible);
    let mut bad = FeatureSet::empty(SymbolId(1), samples::ts());
    bad.quality.stale = true;
    let c = evaluate(&cfg, &input(&bad, &v), &universe(2));
    assert_eq!(
        c.rejections,
        vec![
            RejectCode::NotWarm,
            RejectCode::StaleData,
            RejectCode::PriceBelowMin,
            RejectCode::DollarVolumeLow,
            RejectCode::AtrPctLow,
            RejectCode::SpreadWide,
        ]
    );
}

#[test]
fn tags_follow_their_thresholds() {
    let cfg = ScreenerConfig::default();
    let v = vol();
    let mut fs = good(1);
    let none = evaluate(&cfg, &input(&fs, &v), &universe(2));
    assert_eq!(none.tags, vec![Tag::GapUp, Tag::HighRvol]);
    fs.intraday.gap_pct = Some(0.031); // just above 1.5σ
    fs.daily.squeeze_on = Some(true);
    fs.intraday.efficiency_30m = Some(0.5);
    fs.intraday.ret_open = Some(-0.02); // |ret_open| = 1σ
    fs.daily.dist_high20 = Some(-0.02);
    fs.intraday.spread_bps = Some(12.6);
    let all = tags(
        &cfg,
        &fs,
        Some(&v),
        true,
        Some(&PumpRisk {
            score: 40.0,
            confidence: 0.5,
            evidence: vec![],
        }),
    );
    assert_eq!(
        all,
        vec![
            Tag::GapUp,
            Tag::HighRvol,
            Tag::Squeeze,
            Tag::TrendDay,
            Tag::NearHigh,
            Tag::Catalyst,
            Tag::Illiquid,
            Tag::PumpRisk
        ]
    );
    fs.intraday.gap_pct = Some(-0.04);
    assert!(tags(&cfg, &fs, Some(&v), false, None).contains(&Tag::GapDown));
}

fn with_rvol(id: u32, rvol: f64) -> FeatureSet {
    let mut fs = good(id);
    fs.intraday.rvol_tod = Some(rvol);
    fs
}

#[test]
fn ranking_breaks_ties_by_symbol_and_keeps_top_plus_held() {
    let cfg = ScreenerConfig {
        max_candidates: 2,
        max_rejected: 1,
        ..ScreenerConfig::default()
    };
    let v = vol();
    let feats = [
        with_rvol(3, 2.5),
        with_rvol(1, 2.5),
        with_rvol(2, 4.0),
        with_rvol(4, 1.0),
        with_rvol(5, 1.2),
    ];
    let mut rej_a = good(6);
    rej_a.quality.stale = true;
    let mut rej_b = good(7);
    rej_b.quality.halted = true;
    rej_b.intraday.rvol_tod = Some(1.0);
    let mut inputs: Vec<ScanInput<'_>> = feats.iter().map(|f| input(f, &v)).collect();
    inputs[3].held = true; // symbol 4, rank 5
    inputs.push(input(&rej_a, &v));
    inputs.push(ScanInput {
        held: true,
        ..input(&rej_b, &v)
    });
    let out = scan(&cfg, &inputs, &universe(8));
    let ids: Vec<(u32, Option<u32>)> = out.iter().map(|c| (c.symbol.0, c.rank)).collect();
    assert_eq!(
        ids,
        vec![(2, Some(1)), (1, Some(2)), (4, Some(5)), (6, None), (7, None)]
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// Shuffling the inputs never changes the output.
    #[test]
    fn scan_is_independent_of_input_order(
        rvols in proptest::collection::vec(0.5f64..5.0, 1..25),
        seed in any::<u64>(),
        stale_mask in any::<u32>(),
    ) {
        let cfg = ScreenerConfig { max_candidates: 5, max_rejected: 3, ..ScreenerConfig::default() };
        let v = vol();
        let feats: Vec<FeatureSet> = rvols
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let mut f = with_rvol(i as u32 + 1, (r * 4.0).round() / 4.0); // force ties
                f.quality.stale = ((stale_mask >> (i % 32)) & 1) == 1;
                f
            })
            .collect();
        let u = universe(feats.len() as u32 + 1);
        let inputs: Vec<ScanInput<'_>> = feats.iter().map(|f| input(f, &v)).collect();
        let base = scan(&cfg, &inputs, &u);
        // Fisher–Yates with a simple LCG keyed by the seed.
        let mut shuffled = inputs.clone();
        let mut s = seed | 1;
        for i in (1..shuffled.len()).rev() {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let j = (s >> 33) as usize % (i + 1);
            shuffled.swap(i, j);
        }
        prop_assert_eq!(&base, &scan(&cfg, &shuffled, &u));
        // Ranks are 1.. in output order among eligible, scores non-increasing.
        let ranked: Vec<&ScreenerCandidate> = base.iter().filter(|c| c.eligible).collect();
        for (k, c) in ranked.iter().enumerate() {
            prop_assert_eq!(c.rank, Some(k as u32 + 1));
            if k > 0 { prop_assert!(ranked[k - 1].score >= c.score); }
        }
        prop_assert!(base.iter().all(|c| (0.0..=100.0).contains(&c.score)));
    }
}
