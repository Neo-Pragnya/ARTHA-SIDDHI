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
    assert_eq!(p.p, 0.995);
    assert!(p.lo <= p.p && p.p <= p.hi);
    let p = c.calibrate("a", 0.4);
    assert!((p.lo - 0.25).abs() < 1e-12 && (p.hi - 0.55).abs() < 1e-12);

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
