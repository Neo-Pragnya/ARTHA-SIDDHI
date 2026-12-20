//! One outcome estimate (docs/07 §6.3: under 4 ms, 8 ms for a full session): 2,048 antithetic pairs, Student-t(5),
//! seasonal volatility, posterior drift path; and the same plans under the conditional entry model (WP-47), paths
//! from the last close with a stop-entry 0.2 σ_day above it, five day types and the entry window included.
#![allow(missing_docs)]

use artha_core::plan::Side;
use criterion::{Criterion, criterion_group, criterion_main};
use siddhi_models::{
    DriftInput, EntryKind, EntryStage, OutcomeRequest, RngKey, Shocks, VolInput, prior_seasonal,
    simulate_outcome,
};
use std::hint::black_box;

fn bench(c: &mut Criterion) {
    let seasonal = prior_seasonal();
    let drift = vec![0.03; 66];
    let mk = |minute: u16, horizon: u32, stop: f64, target: f64| OutcomeRequest {
        side: Side::Long,
        entry: 50.0,
        stop,
        target,
        horizon_min: horizon,
        minute,
        vol: VolInput::Seasonal {
            sigma2_day: 0.02f64.powi(2),
            seasonal: &seasonal,
        },
        drift: DriftInput::Posterior {
            path_5m: &drift,
            sigma_day: 0.02,
            shrink: 0.5,
            cap: 0.75,
        },
        shocks: Shocks::StudentT(5.0),
        pairs: 2048,
        stop_slip_r: 0.05,
        entry_stage: None,
    };
    // typical intraday plan: stop 0.5 σ_day away, target 2R, 2-hour horizon from 10:30
    let typical = mk(60, 120, 49.5, 51.0);
    // worst case: wide barriers, whole session left
    let wide = mk(0, 390, 48.0, 54.0);
    let key = RngKey::new(1, artha_core::rng::tag::OUTCOME, 7, 12345);
    c.bench_function("outcome_estimate_typical", |b| {
        b.iter(|| simulate_outcome(black_box(&typical), black_box(&key)));
    });
    let gauss = OutcomeRequest {
        shocks: Shocks::Gaussian,
        ..typical
    };
    c.bench_function("outcome_estimate_typical_gaussian", |b| {
        b.iter(|| simulate_outcome(black_box(&gauss), black_box(&key)));
    });
    c.bench_function("outcome_estimate_full_session_wide", |b| {
        b.iter(|| simulate_outcome(black_box(&wide), black_box(&key)));
    });
    // Conditional entry model: five day types with their own drift paths; the typical plan's entry may fill for
    // 30 minutes, the wide plan's for 60.
    let types: Vec<Vec<f64>> = [0.01, 0.06, -0.01, -0.06, 0.0]
        .iter()
        .map(|v| vec![*v; 78])
        .collect();
    let stage = |window: u32| EntryStage {
        last_px: 50.0 * (1.0 - 0.2 * 0.02),
        kind: EntryKind::Rise,
        window_min: window,
        weights: [0.15, 0.3, 0.1, 0.15, 0.3],
        type_paths: &types,
    };
    let typical_c = OutcomeRequest {
        entry_stage: Some(stage(30)),
        ..typical
    };
    let wide_c = OutcomeRequest {
        entry_stage: Some(stage(60)),
        ..wide
    };
    c.bench_function("outcome_estimate_typical_conditional", |b| {
        b.iter(|| simulate_outcome(black_box(&typical_c), black_box(&key)));
    });
    c.bench_function("outcome_estimate_full_session_wide_conditional", |b| {
        b.iter(|| simulate_outcome(black_box(&wide_c), black_box(&key)));
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
