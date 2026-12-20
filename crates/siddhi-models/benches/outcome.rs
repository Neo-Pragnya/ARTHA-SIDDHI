//! One outcome estimate (docs/07 §6.3: under 4 ms): 2,048 antithetic pairs, Student-t(5), seasonal volatility,
//! posterior drift path.
#![allow(missing_docs)]

use artha_core::plan::Side;
use criterion::{Criterion, criterion_group, criterion_main};
use siddhi_models::{DriftInput, OutcomeRequest, RngKey, Shocks, VolInput, prior_seasonal, simulate_outcome};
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
}

criterion_group!(benches, bench);
criterion_main!(benches);
