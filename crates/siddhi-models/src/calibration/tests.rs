use super::*;
use proptest::prelude::*;

fn cases(strategy: &str, n: usize, f: impl Fn(usize) -> (f64, bool)) -> Vec<CalCase> {
    (0..n)
        .map(|i| {
            let (p, hit) = f(i);
            CalCase {
                strategy: strategy.to_owned(),
                p_raw: p,
                hit,
            }
        })
        .collect()
}

#[test]
fn status_follows_case_count() {
    let cfg = SiddhiConfig::default();
    let mk_case = |i: usize| ((i % 10) as f64 / 10.0 + 0.05, i.is_multiple_of(3));
    let c = Calibrator::fit(&cfg, &cases("a", 10, mk_case));
    let p = c.calibrate("a", 0.995);
    assert_eq!(p.status, CalibrationStatus::Uncalibrated);
    // level correction: ȳ = 0.4, mean p_raw = 0.5, w0 = 10/30, so the shift is −0.1/3
    let shift = -0.1 / 3.0;
    assert!((p.p - (0.995 + shift)).abs() < 1e-12, "{}", p.p);
    assert_eq!(p.raw, 0.995);
    assert!(p.lo <= p.p && p.p <= p.hi);
    let p = c.calibrate("a", 0.4);
    assert!((p.lo - (0.25 + shift)).abs() < 1e-12 && (p.hi - (0.55 + shift)).abs() < 1e-12);
    // no case: the raw probability, as before
    let p = Calibrator::new(&cfg).calibrate("a", 0.4);
    assert_eq!((p.p, p.status, p.n), (0.4, CalibrationStatus::Uncalibrated, 0));

    let c = Calibrator::fit(&cfg, &cases("a", 50, mk_case));
    let p = c.calibrate("a", 0.4);
    assert_eq!(p.status, CalibrationStatus::Shrunk);
    assert_eq!(p.n, 50);
    // p = (n·iso + k·p̄)/(n + k)
    let pooled = c.pooled.as_ref().unwrap();
    let want = (50.0 * pooled.map.eval(0.4) + 50.0 * c.base_rate()) / 100.0;
    assert!((p.p - want).abs() < 1e-12);

    let c = Calibrator::fit(&cfg, &cases("a", 150, mk_case));
    let p = c.calibrate("a", 0.4);
    assert_eq!(p.status, CalibrationStatus::Calibrated);
    assert_eq!(p.n, 150);
    // a strategy with too few cases of its own uses the pooled map
    let mut mixed = cases("a", 150, mk_case);
    mixed.extend(cases("b", 30, mk_case));
    let c = Calibrator::fit(&cfg, &mixed);
    assert_eq!(c.calibrate("b", 0.4).n, 180);
    assert_eq!(c.calibrate("a", 0.4).n, 150);
}

#[test]
fn calibrated_interval_is_block_wilson() {
    let cfg = SiddhiConfig::default();
    // perfectly calibrated-ish: hit when (i * 7919) % 100 < 100·p
    let c = Calibrator::fit(
        &cfg,
        &cases("a", 400, |i| {
            let p = (i % 20) as f64 / 20.0 + 0.025;
            (p, ((i * 7919) % 100) as f64 / 100.0 < p)
        }),
    );
    let p = c.calibrate("a", 0.6);
    let f = c.pooled.as_ref().unwrap();
    let b = f.merged.blocks[f.merged.block_index(0.6).unwrap()];
    let (lo, hi) = wilson(b.sum_y as u32, b.n, Z90);
    assert!(b.n >= 20);
    assert!((p.lo - lo.min(p.p)).abs() < 1e-12 && (p.hi - hi.max(p.p)).abs() < 1e-12);
}

proptest! {
    /// Properties 13 and 14 of docs/13 §2: `lo ≤ p ≤ hi`, and a higher raw probability never maps lower.
    #[test]
    fn calibration_properties(
        raw_cases in proptest::collection::vec((0.0f64..1.0, any::<bool>()), 0..300),
        mut probes in proptest::collection::vec(0.0f64..1.0, 2..30),
    ) {
        let cfg = SiddhiConfig::default();
        let cs: Vec<CalCase> = raw_cases
            .iter()
            .map(|(p, h)| CalCase { strategy: "s".into(), p_raw: *p, hit: *h })
            .collect();
        let c = Calibrator::fit(&cfg, &cs);
        probes.sort_by(f64::total_cmp);
        let mut last = f64::NEG_INFINITY;
        for x in probes {
            let p = c.calibrate("s", x);
            prop_assert!(p.lo <= p.p && p.p <= p.hi, "{p:?}");
            prop_assert!((0.0..=1.0).contains(&p.lo) && (0.0..=1.0).contains(&p.hi));
            prop_assert!(p.p >= last - 1e-15, "{} < {last}", p.p);
            last = p.p;
        }
    }

    /// Isotonic output is monotone for any input.
    #[test]
    fn isotonic_is_monotone(mut pairs in proptest::collection::vec((-1.0f64..2.0, -1.0f64..1.0), 1..200)) {
        let m = isotonic_fit(&mut pairs);
        prop_assert!(m.blocks.windows(2).all(|w| w[0].value() <= w[1].value() && w[0].x_hi < w[1].x_lo));
        prop_assert_eq!(m.n() as usize, pairs.len());
    }
}

/// Deterministic pseudo-uniform draw in [0, 1) for case `i` of stream `salt` (splitmix64).
fn u01(i: usize, salt: u64) -> f64 {
    let mut z = (i as u64).wrapping_add(salt.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// `n` cases of `strategy` sharing the raw probabilities of the pool, hit with probability `rate`.
fn playbook(strategy: &str, n: usize, rate: f64, salt: u64) -> Vec<CalCase> {
    cases(strategy, n, |i| {
        (0.2 + 0.6 * u01(i, salt), u01(i, salt + 1) < rate)
    })
}

fn brier_of(c: &Calibrator, cs: &[CalCase], offsets: bool) -> f64 {
    let s: f64 = cs
        .iter()
        .map(|k| {
            let id = if offsets {
                k.strategy.as_str()
            } else {
                "pooled-only"
            };
            let p = c.calibrate(id, k.p_raw).p;
            (p - f64::from(u8::from(k.hit))).powi(2)
        })
        .sum();
    s / cs.len() as f64
}

/// WP-44: two playbooks sharing `p_raw` with target rates 0.35 and 0.60, 60 cases each: the offsets lower
/// the Brier score of both against the pooled map alone; the offsets carry the right sign and weight.
#[test]
fn offsets_lower_the_brier_score_of_two_different_playbooks() {
    let cfg = SiddhiConfig::default();
    for salt in [11u64, 23, 37] {
        let mut cs = playbook("low", 60, 0.35, salt);
        cs.extend(playbook("high", 60, 0.60, salt + 100));
        let c = Calibrator::fit(&cfg, &cs);
        let (lo, hi) = (&c.offsets()["low"], &c.offsets()["high"]);
        assert_eq!((lo.n, hi.n), (60, 60));
        assert!((lo.weight - 60.0 / 110.0).abs() < 1e-12);
        assert!(lo.delta < 0.0 && hi.delta > 0.0, "{lo:?} {hi:?}");
        for id in ["low", "high"] {
            let mine: Vec<CalCase> = cs.iter().filter(|k| k.strategy == id).cloned().collect();
            let (with, without) = (brier_of(&c, &mine, true), brier_of(&c, &mine, false));
            assert!(with < without, "salt {salt} {id}: {with} ≥ {without}");
        }
        // status and n stay the pooled ones; the interval holds p
        let (p, q) = (c.calibrate("low", 0.5), c.calibrate("pooled-only", 0.5));
        assert_eq!((p.status, p.n), (q.status, q.n));
        assert!(p.lo <= p.p && p.p <= p.hi && p.p < q.p);
        // the pooled half-widths, recentred and widened by (1 − w)|δ|
        let extra = (1.0 - lo.weight) * lo.delta.abs();
        if q.lo > 0.0 && p.lo > 0.0 && q.hi < 1.0 && p.hi < 1.0 {
            assert!(((p.hi - p.p) - (q.hi - q.p) - extra).abs() < 1e-12);
            assert!(((p.p - p.lo) - (q.p - q.lo) - extra).abs() < 1e-12);
        }
    }
}

/// WP-44: identical playbooks get offsets within sampling error and agree on the Brier score.
#[test]
fn identical_playbooks_get_small_offsets_and_agree() {
    let cfg = SiddhiConfig::default();
    for salt in [5u64, 17, 29] {
        let mut cs = playbook("a", 60, 0.45, salt);
        cs.extend(playbook("b", 60, 0.45, salt + 100));
        let c = Calibrator::fit(&cfg, &cs);
        // standard error of a 60-case rate near 0.45
        let se = (0.45f64 * 0.55 / 60.0).sqrt();
        for id in ["a", "b"] {
            let o = c.offsets()[id];
            assert!(o.delta.abs() < 3.0 * se, "salt {salt} {id}: {o:?}");
        }
        let a: Vec<CalCase> = cs.iter().filter(|k| k.strategy == "a").cloned().collect();
        let b: Vec<CalCase> = cs.iter().filter(|k| k.strategy == "b").cloned().collect();
        let (ba, bb) = (brier_of(&c, &a, true), brier_of(&c, &b, true));
        let (pa, pb) = (brier_of(&c, &a, false), brier_of(&c, &b, false));
        // with offsets the two scores move by no more than they differ without
        assert!(
            (ba - pa).abs() < 0.02 && (bb - pb).abs() < 0.02,
            "{ba} {pa} {bb} {pb}"
        );
    }
}

/// WP-44: the weight `n_s / (n_s + 50)` grows towards 1; at `cal_full_cases` the own map takes over.
#[test]
fn offset_weight_grows_with_cases_and_the_own_map_takes_over() {
    let cfg = SiddhiConfig::default();
    let mut last = 0.0;
    for n in [1usize, 10, 30, 60, 99] {
        let mut cs = playbook("big", 200, 0.45, 3);
        cs.extend(playbook("s", n, 0.6, 9));
        let c = Calibrator::fit(&cfg, &cs);
        let w = c.offsets()["s"].weight;
        assert!((w - n as f64 / (n as f64 + OFFSET_PRIOR_CASES)).abs() < 1e-12);
        assert!(w > last);
        last = w;
    }
    assert!(last > 0.66);
    let mut cs = playbook("big", 200, 0.45, 3);
    cs.extend(playbook("s", 100, 0.6, 9));
    let c = Calibrator::fit(&cfg, &cs);
    assert!(!c.offsets().contains_key("s"));
    assert_eq!(c.calibrate("s", 0.5).n, 100);
    // a strategy with no cases, or an uncalibrated pool, gets no offset
    assert!(!c.offsets().contains_key("none"));
    let c = Calibrator::fit(&cfg, &playbook("s", 10, 0.6, 9));
    assert!(c.offsets().is_empty());
    assert_eq!(c.calibrate("s", 0.5).status, CalibrationStatus::Uncalibrated);
}

/// WP-44: a single strategy's offset against its own shrunk pool is zero (the shrunk map keeps the mean).
#[test]
fn a_lone_strategy_gets_no_shift() {
    let cfg = SiddhiConfig::default();
    let cs = playbook("s", 60, 0.45, 41);
    let c = Calibrator::fit(&cfg, &cs);
    assert!(c.offsets()["s"].delta.abs() < 1e-12, "{:?}", c.offsets()["s"]);
}

/// Cases of strategy `a` with a constant `p_raw` and `hits` targets out of `n` (order does not matter to a fit).
fn constant_cases(n: usize, p_raw: f64, hits: usize) -> Vec<CalCase> {
    cases("a", n, |i| (p_raw, i < hits))
}

#[test]
fn level_correction_moves_a_low_raw_probability_toward_the_observed_rate() {
    // p_raw 0.25 for events with a true rate of 0.50: after 10 cases (5 targets) the stated probability lies
    // strictly between the two, and its Brier score against the true rate is lower than p_raw's.
    let cfg = SiddhiConfig::default();
    let cs = constant_cases(10, 0.25, 5);
    assert_eq!(cs.iter().filter(|c| c.hit).count(), 5);
    let c = Calibrator::fit(&cfg, &cs);
    let l = c.level().unwrap();
    assert_eq!(l.n, 10);
    assert!((l.delta - 0.25).abs() < 1e-12 && (l.weight - 1.0 / 3.0).abs() < 1e-12);
    let p = c.calibrate("a", 0.25);
    assert_eq!(p.status, CalibrationStatus::Uncalibrated);
    assert!(0.25 < p.p && p.p < 0.5, "{}", p.p);
    // expected Brier score of a constant forecast q against Bernoulli(0.5): 0.25 + (q − 0.5)²
    let brier = |q: f64| 0.25 + (q - 0.5) * (q - 0.5);
    assert!(brier(p.p) < brier(0.25));
    println!(
        "n = 10: stated {:.4} (raw 0.25); Brier {:.4} against {:.4}",
        p.p,
        brier(p.p),
        brier(0.25)
    );
}

#[test]
fn level_correction_stays_within_sampling_error_when_raw_is_right() {
    // p_raw equal to the true rate (0.30): over 200 simulated calibration sets of 5–19 cases, the shift w0·δ0
    // stays within 3.5 standard errors of δ0 (scaled by w0) every time, and is centred near zero.
    use crate::stream::{RngKey, rng_for};
    use rand::Rng;
    let cfg = SiddhiConfig::default();
    let mut rng = rng_for(&RngKey::new(9, artha_core::rng::tag::TEST + 7, 0, 0));
    let mut mean_shift = 0.0;
    for rep in 0..200 {
        let n = 5 + rep % 15;
        let hits: Vec<bool> = (0..n)
            .map(|_| (rng.next_u64() as f64 / u64::MAX as f64) < 0.3)
            .collect();
        let cs = cases("a", n, |i| (0.3, hits[i]));
        let l = Calibrator::fit(&cfg, &cs).level().unwrap();
        let se = (0.3f64 * 0.7 / n as f64).sqrt();
        assert!(
            l.shift().abs() <= 3.5 * l.weight * se,
            "rep {rep}: n {n} shift {}",
            l.shift()
        );
        mean_shift += l.shift() / 200.0;
    }
    println!("mean shift over 200 sets: {mean_shift:+.4}");
    assert!(mean_shift.abs() < 0.02);
}

#[test]
fn jump_at_twenty_cases_is_measured() {
    // Continuity at n = 20 is not required (docs/07 §7.2); this states the jump for p_raw 0.25, true rate 0.5.
    let cfg = SiddhiConfig::default();
    let at19 = Calibrator::fit(&cfg, &constant_cases(19, 0.25, 10)).calibrate("a", 0.25);
    let at20 = Calibrator::fit(&cfg, &constant_cases(20, 0.25, 10)).calibrate("a", 0.25);
    println!(
        "n = 19: {:.4} ({:?}); n = 20: {:.4} ({:?}); jump {:+.4}",
        at19.p,
        at19.status,
        at20.p,
        at20.status,
        at20.p - at19.p
    );
    assert_eq!(at19.status, CalibrationStatus::Uncalibrated);
    assert_eq!(at20.status, CalibrationStatus::Shrunk);
    // n = 19: 0.25 + (19/39)·(10/19 − 0.25); n = 20: the shrunk map gives the base rate 0.5 exactly.
    assert!((at19.p - (0.25 + 19.0 / 39.0 * (10.0 / 19.0 - 0.25))).abs() < 1e-12);
    assert!((at20.p - 0.5).abs() < 1e-12);
}

#[test]
fn offsets_wait_for_the_pooled_map() {
    // Below 20 pooled cases only the level correction applies; no playbook offset is fitted.
    let cfg = SiddhiConfig::default();
    let mut cs = constant_cases(10, 0.25, 5);
    cs.extend(cases("b", 5, |_| (0.25, false)));
    let c = Calibrator::fit(&cfg, &cs);
    assert!(c.offsets().is_empty());
    assert_eq!(c.calibrate("a", 0.25).p, c.calibrate("b", 0.25).p);
}
