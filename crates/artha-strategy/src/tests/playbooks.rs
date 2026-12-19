//! Every playbook: a proposing case, a forming-but-abstaining case, skip cases, invalidation, and the
//! plan invariants of docs/08 §7 over perturbed inputs.

use super::*;
use crate::build::round_tick;
use crate::{PlanDraft, Proposal, Verdict, common_rules};
use proptest::prelude::*;

fn plan(id: &str, f: &Fixture) -> PlanDraft {
    match strategy(id).propose(&f.ctx()) {
        Proposal::Plan(d) => d,
        other => panic!("{id}: expected a plan, got {other:?}"),
    }
}

fn abstains(id: &str, f: &Fixture) -> Vec<Evidence> {
    match strategy(id).propose(&f.ctx()) {
        Proposal::Abstain(AbstainCode::NoSetup, ev) => ev,
        other => panic!("{id}: expected NoSetup, got {other:?}"),
    }
}

fn skips(id: &str, f: &Fixture) {
    assert_eq!(strategy(id).propose(&f.ctx()), Proposal::Skip, "{id}");
}

fn failed_keys(ev: &[Evidence]) -> Vec<&str> {
    ev.iter()
        .filter(|e| e.note.as_deref().is_some_and(|n| !n.ends_with("pass")))
        .map(|e| e.key.as_str())
        .collect()
}

/// The invariants of docs/08 §7 for any emitted plan.
fn check_invariants(d: &PlanDraft, f: &Fixture) {
    let entry = d.entry_px();
    assert!(d.stop_px < entry && entry < d.targets[0].px, "{d:?}");
    for px in [d.stop_px, entry, d.targets[0].px] {
        assert!((round_tick(px) - px).abs() < 1e-9, "not on the tick: {px}");
    }
    if let EntrySpec::StopLimit { trigger, limit } = d.entry {
        assert!(limit >= trigger && (round_tick(limit) - limit).abs() < 1e-9);
    }
    assert!(d.r_per_share > 0.0 && (d.r_per_share - (entry - d.stop_px)).abs() < 1e-9);
    assert!((d.targets.iter().map(|t| t.frac).sum::<f64>() - 1.0).abs() < 1e-12);
    assert!(
        d.created < d.expiry && d.expiry < d.time_stop && d.time_stop < f.session.close,
        "{d:?}"
    );
    assert!(d.time_stop <= f.ctx().flat_by);
    assert!(d.est_cost_per_share > 0.0 && d.est_cost_per_share.is_finite());
    assert_eq!(d.side, Side::Long);
    assert_eq!(d.invalidation.len(), 1);
}

#[test]
fn orb_long_proposes_abstains_and_skips() {
    let f = orb();
    let d = plan("orb_long", &f);
    check_invariants(&d, &f);
    assert_eq!(
        d.entry,
        EntrySpec::StopLimit {
            trigger: 50.01,
            limit: 50.06
        }
    );
    assert_eq!(d.stop_px, 49.5);
    assert_eq!(d.targets[0].px, 51.03);
    assert_eq!(d.thesis, PatternKind::TrendUp);
    assert_eq!(d.time_stop, f.as_of().plus_minutes(120));
    assert_eq!(d.expiry, f.as_of().plus_minutes(20));
    assert_eq!(d.invalidation, vec!["close_below_or_mid"]);
    // A narrow range clamps the stop at 0.8 ATR.
    let mut narrow = orb();
    narrow.features.intraday.or_low = Some(49.9);
    assert_eq!(plan("orb_long", &narrow).stop_px, 49.61);

    let mut weak = orb();
    weak.features.intraday.rvol_tod = Some(1.3);
    assert_eq!(
        failed_keys(&abstains("orb_long", &weak)),
        vec!["intraday.rvol_tod"]
    );
    let mut gap = orb();
    gap.features.intraday.gap_pct = Some(0.07);
    assert_eq!(
        failed_keys(&abstains("orb_long", &gap)),
        vec!["intraday.gap_sigma"]
    );

    let mut quiet = orb();
    quiet.features.intraday.rvol_tod = Some(1.1);
    skips("orb_long", &quiet);
    let mut far = orb();
    far.features.intraday.last = Some(49.8);
    skips("orb_long", &far);
    let mut early = orb();
    early.minute = 14;
    skips("orb_long", &early);
    let mut late = orb();
    late.minute = 56;
    skips("orb_long", &late);
    let mut wrong_bucket = orb();
    wrong_bucket.bucket = Some(BucketId::LateMorning);
    skips("orb_long", &wrong_bucket);
    let mut no_or = orb();
    no_or.features.intraday.or_high = None;
    skips("orb_long", &no_or);
}

#[test]
fn vwap_pullback_long_proposes_abstains_and_skips() {
    let f = vwap_pullback();
    let d = plan("vwap_pullback_long", &f);
    check_invariants(&d, &f);
    assert_eq!(d.entry, EntrySpec::Limit { px: 51.0 });
    assert_eq!(d.stop_px, 50.55);
    assert_eq!(d.targets[0].px, 52.0, "day high gives ≥ 1.2 R");
    let mut low_high = vwap_pullback();
    low_high.features.intraday.day_high = Some(51.3);
    assert_eq!(
        plan("vwap_pullback_long", &low_high).targets[0].px,
        51.9,
        "else entry + 2 R"
    );
    let mut afternoon = vwap_pullback();
    afternoon.bucket = Some(BucketId::Afternoon);
    afternoon.minute = 280;
    assert!(matches!(
        strategy("vwap_pullback_long").propose(&afternoon.ctx()),
        Proposal::Plan(_)
    ));

    let mut one_low = vwap_pullback();
    one_low.features.intraday.higher_lows = Some(1.0);
    assert_eq!(
        failed_keys(&abstains("vwap_pullback_long", &one_low)),
        vec!["intraday.higher_lows"]
    );
    let mut falling = vwap_pullback();
    falling.features.intraday.ret_5m = Some(-0.001);
    assert_eq!(
        failed_keys(&abstains("vwap_pullback_long", &falling)),
        vec!["intraday.ret_5m"]
    );

    let mut choppy = vwap_pullback();
    choppy.features.intraday.above_vwap_frac = Some(0.5);
    skips("vwap_pullback_long", &choppy);
    let mut midday = vwap_pullback();
    midday.bucket = Some(BucketId::Midday);
    skips("vwap_pullback_long", &midday);
}

#[test]
fn plunge_reclaim_long_proposes_abstains_and_skips() {
    let f = plunge_reclaim();
    let d = plan("plunge_reclaim_long", &f);
    check_invariants(&d, &f);
    assert_eq!(
        d.entry,
        EntrySpec::StopLimit {
            trigger: 49.61,
            limit: 49.66
        }
    );
    assert_eq!(d.stop_px, 48.9);
    assert_eq!(d.targets[0].px, 51.03, "open too close: entry + 2 R");
    assert_eq!(d.thesis, PatternKind::PlungeRecover);
    let mut tight = plunge_reclaim();
    tight.features.intraday.last_pivot_low = Some(49.4);
    assert_eq!(
        plan("plunge_reclaim_long", &tight).targets[0].px,
        50.0,
        "the open gives ≥ 1.2 R"
    );

    let mut unsure = plunge_reclaim();
    unsure.p(PLUNGE, 0.3);
    assert_eq!(
        failed_keys(&abstains("plunge_reclaim_long", &unsure)),
        vec!["day_type.p_plunge_recover"]
    );
    let mut whipsaw = plunge_reclaim();
    whipsaw.features.intraday.vwap_cross_count = Some(4.0);
    assert_eq!(
        failed_keys(&abstains("plunge_reclaim_long", &whipsaw)),
        vec!["intraday.vwap_cross_count"]
    );

    let mut fresh_low = plunge_reclaim();
    fresh_low.features.intraday.lod_age_min = Some(10.0);
    skips("plunge_reclaim_long", &fresh_low);
    let mut shallow = plunge_reclaim();
    shallow.features.intraday.day_low = Some(49.5);
    skips("plunge_reclaim_long", &shallow);
}

#[test]
fn range_revert_long_proposes_abstains_and_skips() {
    let f = range_revert();
    let d = plan("range_revert_long", &f);
    check_invariants(&d, &f);
    assert_eq!(d.entry, EntrySpec::Limit { px: 49.0 });
    assert_eq!(d.stop_px, 48.56);
    assert_eq!(d.targets[0].px, 49.6);
    assert_eq!(d.thesis, PatternKind::Range);

    let mut trending = range_revert();
    trending.features.intraday.adx_5m = Some(18.0);
    assert_eq!(
        failed_keys(&abstains("range_revert_long", &trending)),
        vec!["intraday.adx_5m"]
    );
    let mut no_room = range_revert();
    no_room.features.intraday.vwap = Some(49.1);
    assert_eq!(
        failed_keys(&abstains("range_revert_long", &no_room)),
        vec!["plan.vwap_room_cost_multiple"]
    );

    let mut not_range = range_revert();
    not_range.p(RANGE, 0.4);
    skips("range_revert_long", &not_range);
    let mut high = range_revert();
    high.features.intraday.range_pos = Some(0.5);
    skips("range_revert_long", &high);
}

#[test]
fn range_break_long_proposes_abstains_and_skips() {
    let f = range_break();
    let d = plan("range_break_long", &f);
    check_invariants(&d, &f);
    assert_eq!(
        d.entry,
        EntrySpec::StopLimit {
            trigger: 51.01,
            limit: 51.05
        }
    );
    assert_eq!(d.stop_px, 50.32);
    assert_eq!(d.targets[0].px, 52.39);
    assert_eq!(d.time_stop, f.ctx().flat_by);

    let mut no_trend = range_break();
    no_trend.p(TREND_UP, 0.2);
    assert_eq!(
        failed_keys(&abstains("range_break_long", &no_trend)),
        vec!["day_type.p_trend_up"]
    );
    let mut wide = range_break();
    wide.features.intraday.range_30m_atr = Some(2.2);
    assert_eq!(
        failed_keys(&abstains("range_break_long", &wide)),
        vec!["intraday.range_30m_atr"]
    );

    let mut below = range_break();
    below.features.intraday.last = Some(50.4);
    skips("range_break_long", &below);
    let mut flat_day = range_break();
    flat_day.features.intraday.ret_open = Some(0.005);
    skips("range_break_long", &flat_day);
}

#[test]
fn power_hour_long_proposes_abstains_and_skips() {
    let f = power_hour();
    let d = plan("power_hour_long", &f);
    check_invariants(&d, &f);
    assert_eq!(d.entry, EntrySpec::Limit { px: 52.01 });
    assert_eq!(d.stop_px, 51.4);
    assert_eq!(d.targets[0].px, 52.92);
    assert_eq!(d.time_stop, f.ctx().flat_by);
    assert_eq!(d.expiry, f.as_of().plus_minutes(5));

    let mut sloppy = power_hour();
    sloppy.features.intraday.efficiency_30m = Some(0.3);
    assert_eq!(
        failed_keys(&abstains("power_hour_long", &sloppy)),
        vec!["intraday.efficiency_30m"]
    );

    let mut mid_range = power_hour();
    mid_range.features.intraday.range_pos = Some(0.5);
    skips("power_hour_long", &mid_range);
    let mut too_late = power_hour();
    too_late.minute = 371;
    skips("power_hour_long", &too_late);
    let mut too_early = power_hour();
    too_early.minute = 329;
    skips("power_hour_long", &too_early);
}

#[test]
fn power_hour_window_follows_an_early_close() {
    let mut f = power_hour();
    let day = TradingDay::from_ymd(2025, 11, 28).unwrap();
    f.session = UsEquityCalendar.session_bounds(day);
    assert!(f.session.early_close);
    f.minute = 160; // 12:10 on a 13:00 close: 50 minutes before the close
    let ctx = StrategyContext {
        flat_by: f.session.close.plus_minutes(-10),
        ..f.ctx()
    };
    assert!(matches!(
        strategy("power_hour_long").propose(&ctx),
        Proposal::Plan(_)
    ));
    f.minute = 340;
    skips("power_hour_long", &f);
}

#[test]
fn no_entry_when_no_time_is_left_before_flat_by() {
    let f = power_hour();
    let ctx = StrategyContext {
        flat_by: f.as_of().plus_minutes(1),
        ..f.ctx()
    };
    assert_eq!(strategy("power_hour_long").propose(&ctx), Proposal::Skip);
}

#[test]
fn prices_that_do_not_order_abstain() {
    let mut f = power_hour();
    f.features.intraday.vwap = Some(52.5); // stop above entry
    let ev = abstains("power_hour_long", &f);
    assert!(ev.iter().any(|e| e.key == "plan.prices_ordered"));
}

#[test]
fn invalidation_codes() {
    let p = samples::plan();
    let mut f = orb();
    assert_eq!(strategy("orb_long").invalidated(&f.ctx(), &p), None);
    f.features.intraday.last = Some(49.4);
    assert_eq!(
        strategy("orb_long").invalidated(&f.ctx(), &p).as_deref(),
        Some("close_below_or_mid")
    );

    for id in ["vwap_pullback_long", "range_break_long"] {
        let mut f = vwap_pullback();
        assert_eq!(strategy(id).invalidated(&f.ctx(), &p), None);
        let i = &mut f.features.intraday;
        i.last = Some(50.7);
        i.ret_5m = Some(0.001); // previous close ≈ 50.65, also below
        i.vwap_slope = Some(0.0);
        assert_eq!(
            strategy(id).invalidated(&f.ctx(), &p).as_deref(),
            Some("close_below_vwap_2bars"),
            "{id}"
        );
        f.features.intraday.ret_5m = Some(-0.01); // previous close ≈ 51.21, above
        assert_eq!(strategy(id).invalidated(&f.ctx(), &p), None, "{id}: one bar only");
    }

    let mut f = plunge_reclaim();
    let mut held = samples::plan();
    held.created = f.as_of().plus_minutes(-10);
    assert_eq!(strategy("plunge_reclaim_long").invalidated(&f.ctx(), &held), None);
    f.features.intraday.lod_age_min = Some(3.0);
    assert_eq!(
        strategy("plunge_reclaim_long")
            .invalidated(&f.ctx(), &held)
            .as_deref(),
        Some("new_low_of_day")
    );

    let mut f = range_revert();
    assert_eq!(strategy("range_revert_long").invalidated(&f.ctx(), &p), None);
    f.features.intraday.adx_5m = Some(26.0);
    assert_eq!(
        strategy("range_revert_long").invalidated(&f.ctx(), &p).as_deref(),
        Some("adx_rising_above_25")
    );

    let mut f = power_hour();
    f.features.intraday.ema20_5m = Some(51.5);
    assert_eq!(strategy("power_hour_long").invalidated(&f.ctx(), &p), None);
    f.features.intraday.last = Some(51.4);
    assert_eq!(
        strategy("power_hour_long").invalidated(&f.ctx(), &p).as_deref(),
        Some("close_below_ema20_5m")
    );
}

#[test]
fn proposing_fixtures_pass_the_common_rules() {
    let cfg = StrategiesConfig::default();
    let out = samples::outcome();
    for (id, f) in all() {
        let d = plan(id, &f);
        assert_eq!(common_rules(&cfg, &f.ctx(), &d, &out), Verdict::Pass, "{id}");
    }
}

fn all() -> [(&'static str, Fixture); 6] {
    [
        ("orb_long", orb()),
        ("vwap_pullback_long", vwap_pullback()),
        ("plunge_reclaim_long", plunge_reclaim()),
        ("range_revert_long", range_revert()),
        ("range_break_long", range_break()),
        ("power_hour_long", power_hour()),
    ]
}

#[test]
fn proposals_snapshot() {
    let snap: Vec<(&str, Proposal)> = all()
        .iter()
        .map(|(id, f)| (*id, strategy(id).propose(&f.ctx())))
        .collect();
    insta::assert_json_snapshot!("proposals", snap);
}

/// Scales every present intraday price-like and indicator field of a fixture by a random factor.
fn perturb(f: &mut Fixture, k: &[f64]) {
    let i = &mut f.features.intraday;
    let fields: [&mut Option<f64>; 20] = [
        &mut i.last,
        &mut i.vwap,
        &mut i.atr_5m,
        &mut i.or_high,
        &mut i.or_low,
        &mut i.rvol_tod,
        &mut i.ret_open,
        &mut i.gap_pct,
        &mut i.day_high,
        &mut i.day_low,
        &mut i.last_pivot_low,
        &mut i.high_30m,
        &mut i.low_30m,
        &mut i.range_pos,
        &mut i.range_30m_atr,
        &mut i.pullback_depth,
        &mut i.vwap_dist_atr,
        &mut i.session_open,
        &mut i.efficiency_30m,
        &mut i.above_vwap_frac,
    ];
    for (x, m) in fields.into_iter().zip(k) {
        if let Some(v) = x.as_mut() {
            *v *= m;
        }
    }
}

/// The property below is not vacuous: perturbed inputs still produce plans for every playbook.
#[test]
fn perturbed_inputs_still_propose() {
    let mut s: u64 = 7;
    for (id, base) in all() {
        let mut plans = 0;
        for _ in 0..200 {
            let k: Vec<f64> = (0..20)
                .map(|_| {
                    s = s
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    0.97 + 0.06 * ((s >> 11) as f64 / (1u64 << 53) as f64)
                })
                .collect();
            let mut f = base.clone();
            perturb(&mut f, &k);
            if let Proposal::Plan(d) = strategy(id).propose(&f.ctx()) {
                check_invariants(&d, &f);
                plans += 1;
            }
        }
        assert!(plans >= 20, "{id}: only {plans} plans out of 200");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// Every plan any playbook emits, on inputs scattered around its proposing case, satisfies the
    /// invariants of docs/08 §7 (prices ordered and on the tick, R > 0, fractions sum to 1, times ordered).
    #[test]
    fn every_emitted_plan_is_well_formed(
        which in 0usize..6,
        k in proptest::collection::vec(0.9f64..1.1, 20),
        minute_shift in -5i32..5,
    ) {
        let (id, mut f) = all()[which].clone();
        perturb(&mut f, &k);
        f.minute = (i32::from(f.minute) + minute_shift) as u16;
        if let Proposal::Plan(d) = strategy(id).propose(&f.ctx()) {
            check_invariants(&d, &f);
        }
    }
}
