//! `siddhi-models` — volatility forecasts, the regime model, barrier probabilities, calibration and resampling.
//!
//! Kind: pure. See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule, and
//! `docs/07-siddhi-inference.md` §2, §3, §6, §7 for the models implemented here.
#![cfg_attr(test, allow(clippy::float_cmp, clippy::unwrap_used, clippy::expect_used))]
// The numerical code keeps the single-letter notation of docs/07 (a, b, σ, μ, k …) so it can be read against the page.
#![allow(clippy::many_single_char_names)]

pub mod calibration;
pub mod error;
pub mod linalg;
pub mod outcome;
pub mod regime;
pub mod scores;
pub mod stream;
pub mod vol;

pub use calibration::{
    CalCase, Calibrator, IsotonicBlock, IsotonicMap, LEVEL_PRIOR_CASES, LevelCorrection, OFFSET_CLIP,
    OFFSET_PRIOR_CASES, PlaybookOffset, TemperatureFit, fit_day_temperature, golden_section_min,
    isotonic_fit, wilson,
};
pub use error::ModelError;
pub use outcome::{
    DriftInput, EntryKind, EntryStage, MIN_ENTERED_PATHS, OutcomeRequest, RawOutcome, Shocks, VolInput,
    allocate_pairs, barrier_prob_analytic, estimate_outcome, expected_r, finish_estimate, outcome_analytic,
    second_moment_r, simulate_outcome,
};
pub use regime::{GaussianHmm, HmmFit, HmmPrior, RegimeModel};
pub use scores::{
    BrierScore, LogLossScore, Reliability, brier, log_loss, multiclass_log_loss, reliability, top1_accuracy,
};
pub use stream::{RngKey, hash_tag, rng_for};
pub use vol::{HarFit, VolModel, fit_har, pace, prior_seasonal};
