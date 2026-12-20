//! `artha-eval` — trade and run metrics, attribution, calibration and truth reports.
//!
//! Kind: pure. See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule and
//! `docs/11-evaluation-and-backtest.md` for the definitions. Every ratio is `None` below its minimum
//! sample (`MIN_TRADES` trades; `MIN_SESSIONS` sessions for intervals; `MIN_RETURNS` daily returns for
//! the Sharpe family). Randomness (the bootstrap) is seeded by the caller.
#![cfg_attr(test, allow(clippy::float_cmp, clippy::unwrap_used, clippy::expect_used))]

pub mod aggregate;
pub mod bootstrap;
pub mod calibration;
pub mod compare;
pub mod input;
pub mod metrics;
pub mod record;
pub mod sharpe;
mod stats;
pub mod truth;

pub use aggregate::{BacktestMeta, SeedRun, aggregate, equity_band};
pub use bootstrap::{BOOTSTRAP_REPS, MEAN_BLOCK, MIN_SESSIONS, stationary_bootstrap_ci};
pub use calibration::{RELIABILITY_BINS, calibration};
pub use compare::{COMPARE_RESAMPLES, compare};
pub use input::{GroupBy, RunCounts, ShadowTally};
pub use metrics::{MIN_TRADES, daily_returns, groups, max_drawdown, session_of, summarize};
pub use record::{
    Checkpoint, DayTypeSnapshot, InferenceRecord, PlanOutcome, SessionInference, SymbolInference,
    episode_probs,
};
pub use sharpe::{MIN_RETURNS, deflated_sharpe, expected_max_sharpe, psr, sharpe, sharpe_daily, sortino};
pub use truth::{CheckpointCount, FirstConfident, day_type_first_confident, truth_report};
