//! Tests of the conditional entry model (docs/07 §6.3, WP-47 Part 2).
#![allow(clippy::too_many_arguments)]
use super::*;
use crate::outcome::{DriftInput, VolInput, simulate_outcome};

const SIGMA: f64 = 0.003;

/// A long plan entered on a rise to `entry`, stop `b` and target `a` (log distances from the entry), paths from
/// `last`, entry window `window` minutes, horizon 390, constant per-minute volatility.
fn req<'a>(
    last: f64,
    entry: f64,
    a: f64,
    b: f64,
    window: u32,
    drift: DriftInput<'a>,
    paths: &'a [Vec<f64>],
    w: [f64; 5],
) -> OutcomeRequest<'a> {
    OutcomeRequest {
        side: Side::Long,
        entry,
        stop: entry * (-b).exp(),
        target: entry * a.exp(),
        horizon_min: 390,
        minute: 0,
        vol: VolInput::Constant { sigma_min: SIGMA },
        drift,
        shocks: Shocks::Gaussian,
        pairs: 2048,
        stop_slip_r: 0.0,
        entry_stage: Some(EntryStage {
            last_px: last,
            kind: EntryKind::Rise,
            window_min: window,
            weights: w,
            type_paths: paths,
        }),
    }
}

fn key(i: u64) -> RngKey {
    RngKey::new(47, artha_core::rng::tag::OUTCOME, i, 0)
}

fn phi(x: f64) -> f64 {
    crate::regime::norm_cdf(x)
}

#[test]
fn price_at_the_entry_gives_the_immediate_numbers() {
    let mut r = req(
        100.0,
        100.0,
        0.012,
        0.008,
        60,
        DriftInput::Constant { mu_min: 0.0001 },
        &[],
        [0.2; 5],
    );
    let cond = simulate_outcome(&r, &key(1)).unwrap();
    r.entry_stage = None;
    let imm = simulate_outcome(&r, &key(1)).unwrap();
    assert_eq!(cond.p_entry, Some(1.0));
    assert_eq!(
        cond.p_target, imm.p_target,
        "at the entry every path enters at step 0: the immediate model"
    );
    // A hair below the entry: nearly every path enters in the first minute; within three standard errors.
    let r = req(
        100.0 * (1.0 - 1e-6),
        100.0,
        0.012,
        0.008,
        60,
        DriftInput::Constant { mu_min: 0.0001 },
        &[],
        [0.2; 5],
    );
    let near = simulate_outcome(&r, &key(2)).unwrap();
    let se = (near.se_target.powi(2) + imm.se_target.powi(2)).sqrt();
    println!(
        "near {:.4} (p_entry {:?}) vs immediate {:.4} ± {se:.4}",
        near.p_target, near.p_entry, imm.p_target
    );
    assert!(near.p_entry.unwrap() > 0.99);
    assert!((near.p_target - imm.p_target).abs() < 3.0 * se);
}

#[test]
fn p_entry_follows_the_reflection_principle() {
    // Gaussian shocks, zero drift, one day type: P(max over T minutes ≥ c) = 2·(1 − Φ(c/(σ√T))).
    for (i, &(c, window)) in [(0.005, 60u32), (0.01, 60), (0.01, 120), (0.02, 200)]
        .iter()
        .enumerate()
    {
        let r = req(
            100.0,
            100.0 * f64::exp(c),
            0.012,
            0.008,
            window,
            DriftInput::Zero,
            &[],
            [1.0, 0.0, 0.0, 0.0, 0.0],
        );
        let got = simulate_outcome(&r, &key(10 + i as u64))
            .unwrap()
            .p_entry
            .unwrap();
        let want = 2.0 * (1.0 - phi(c / (SIGMA * f64::from(window).sqrt())));
        let se = (want * (1.0 - want) / 4096.0).sqrt();
        println!("c {c} T {window}: p_entry {got:.4}, reflection {want:.4} ± {se:.4}");
        assert!((got - want).abs() < 3.0 * se, "c {c} T {window}: {got} vs {want}");
    }
}

/// Five-minute drift paths (units of σ_day) of a day rising and a day falling by `amp` σ_day over the session.
fn opposite_paths(amp: f64) -> Vec<Vec<f64>> {
    let up = vec![amp / 78.0; 78];
    let down = vec![-amp / 78.0; 78];
    vec![Vec::new(), up, Vec::new(), down, Vec::new()]
}

#[test]
fn opposite_day_types_raise_the_target_rate_given_a_long_stop_entry() {
    // Half the posterior on a rising day, half on a falling one: the posterior-mean drift is zero, but a path
    // that reaches a stop-entry well above the market is more likely a rising day.
    // Strong, uncapped drifts so the effect stands far above the simulation error (a test of the mechanism).
    let paths = opposite_paths(8.0);
    let zero = vec![0.0; 78];
    let drift = DriftInput::Posterior {
        path_5m: &zero,
        sigma_day: SIGMA * 390f64.sqrt(),
        shrink: 0.5,
        cap: 10.0,
    };
    let w = [0.0, 0.5, 0.0, 0.5, 0.0];
    let typed = simulate_outcome(&req(100.0, 101.5, 0.010, 0.006, 120, drift, &paths, w), &key(20)).unwrap();
    let mean = simulate_outcome(&req(100.0, 101.5, 0.010, 0.006, 120, drift, &[], w), &key(20)).unwrap();
    let se = (typed.se_target.powi(2) + mean.se_target.powi(2)).sqrt();
    println!(
        "P(target | entry): two types {:.4} (p_entry {:.4}), mean drift {:.4} (p_entry {:.4}), se {se:.4}",
        typed.p_target,
        typed.p_entry.unwrap(),
        mean.p_target,
        mean.p_entry.unwrap()
    );
    assert!(typed.p_target > mean.p_target + 3.0 * se);
    assert!((typed.p_target + typed.p_stop + typed.p_timeout - 1.0).abs() < 1e-12);
}

#[test]
fn p_entry_falls_as_the_entry_moves_away() {
    let mut last = 1.0;
    for (i, c) in [0.002, 0.005, 0.01, 0.02].iter().enumerate() {
        let r = req(
            100.0,
            100.0 * f64::exp(*c),
            0.012,
            0.008,
            120,
            DriftInput::Zero,
            &[],
            [0.2; 5],
        );
        let p = simulate_outcome(&r, &key(30 + i as u64))
            .unwrap()
            .p_entry
            .unwrap();
        assert!(p < last, "c {c}: {p} not below {last}");
        last = p;
    }
}

#[test]
fn same_inputs_same_output_and_thin_support_falls_back() {
    let r = req(
        100.0,
        100.8,
        0.012,
        0.008,
        90,
        DriftInput::Constant { mu_min: 0.00005 },
        &[],
        [0.2; 5],
    );
    assert_eq!(
        simulate_outcome(&r, &key(40)).unwrap(),
        simulate_outcome(&r, &key(40)).unwrap()
    );
    // An entry 8 % away in 30 minutes: almost no path enters, so the estimate is the immediate one.
    let far = req(100.0, 108.0, 0.012, 0.008, 30, DriftInput::Zero, &[], [0.2; 5]);
    let got = simulate_outcome(&far, &key(41)).unwrap();
    let mut imm = far;
    imm.entry_stage = None;
    let want = simulate_outcome(&imm, &key(41)).unwrap();
    assert!(got.low_entry_support);
    assert!(got.p_entry.unwrap() * 4096.0 < f64::from(MIN_ENTERED_PATHS));
    assert_eq!(got.p_target, want.p_target);
}

#[test]
fn pairs_split_by_largest_remainder_and_keep_the_mean_drift() {
    assert_eq!(allocate_pairs(&[0.25, 0.75], 2048), vec![512, 1536]);
    assert_eq!(allocate_pairs(&[1.0, 1.0, 1.0], 10), vec![4, 3, 3]);
    assert_eq!(allocate_pairs(&[0.0, f64::NAN, -1.0], 10), vec![0, 0, 0]);
    let a = allocate_pairs(&[0.1, 0.2, 0.3, 0.15, 0.25], 2048);
    assert_eq!(a.iter().sum::<u32>(), 2048);
    // Without a binding cap, the pair-weighted drift equals the posterior-mean drift.
    let paths = vec![
        vec![0.4 / 78.0; 78],
        vec![1.0 / 78.0; 78],
        Vec::new(),
        vec![-0.6 / 78.0; 78],
        Vec::new(),
    ];
    let w = [0.25, 0.5, 0.0, 0.25, 0.0];
    let mean_path: Vec<f64> = (0..78)
        .map(|j| w[0] * paths[0][j] + w[1] * paths[1][j] + w[3] * paths[3][j])
        .collect();
    let drift = |p: &'static [f64]| DriftInput::Posterior {
        path_5m: p,
        sigma_day: SIGMA * 390f64.sqrt(),
        shrink: 0.5,
        cap: 10.0,
    };
    let mean_path: &'static [f64] = Box::leak(mean_path.into_boxed_slice());
    let typed = simulate_outcome(
        &req(100.0, 100.3, 0.012, 0.008, 120, drift(mean_path), &paths, w),
        &key(50),
    )
    .unwrap();
    let mut imm = req(100.0, 100.3, 0.012, 0.008, 120, drift(mean_path), &paths, w);
    imm.entry_stage = None;
    let im = simulate_outcome(&imm, &key(50)).unwrap();
    assert!(
        (typed.drift_used - im.drift_used).abs() < 1e-12,
        "{} vs {}",
        typed.drift_used,
        im.drift_used
    );
}
