//! The conditional entry model in a run (docs/07 §6.2, WP-47 Part 2): every simulated plan states `p_entry`,
//! its probabilities sum to one given entry, plans with too little support say so, and the run is reproducible.
//! Results are on a synthetic market.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use artha_core::inference::OutcomeEntryModel;
use artha_engine::run_backtest;

#[test]
fn conditional_runs_state_p_entry_and_repeat() {
    let mut cfg = common::with_burn_in(common::forced_trend_config(7, 30, 3), 2);
    cfg.siddhi.outcome_entry_model = OutcomeEntryModel::Conditional;
    let cfg = cfg.with_hash().expect("hash");
    let a = run_backtest(&cfg).expect("run");
    let b = run_backtest(&cfg).expect("run");
    assert_eq!(a.output_hash, b.output_hash, "same inputs, same output");
    assert!(
        !a.resolutions.is_empty(),
        "the forced trend-up run proposed plans"
    );
    let mut low = 0;
    for (p, _) in &a.resolutions {
        let o = &p.outcome;
        let pe = o.p_entry.expect("every simulated plan states p_entry");
        assert!(pe > 0.0 && pe <= 1.0, "p_entry {pe}");
        assert!((o.p_target.raw + o.p_stop + o.p_timeout - 1.0).abs() < 1e-9);
        if p.evidence.iter().any(|e| e.key == "outcome.low_entry_support") {
            low += 1;
            assert!(pe * f64::from(o.n_paths) < f64::from(siddhi_models::MIN_ENTERED_PATHS));
        }
    }
    println!("{} plans, {low} with low entry support", a.resolutions.len());
}
