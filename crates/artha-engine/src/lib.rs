//! `artha-engine` — the kernel: wiring of the pipeline stages, scheduling by virtual time, run and backtest drivers.
//!
//! Kind: deterministic kernel; no I/O, no async, no wall clock. See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule.
//!
//! - [`Kernel`] (`new`, `step`, `view`) runs the eleven stages of docs/02 §4 in order ([`stages`]).
//! - [`run_backtest`] runs a configuration to the end; [`PaperSession`] steps it by event, minute,
//!   scan, bucket or session and applies commands at step boundaries.
//! - [`OutputHasher`] hashes the output stream for the determinism tests.
#![cfg_attr(test, allow(clippy::float_cmp))]

mod commands;
pub mod drivers;
mod emit;
pub mod hasher;
mod kernel;
mod limits;
pub mod schedule;
pub mod stages;
pub mod view;

pub use drivers::backtest::{
    RunOutcome, expected_worker_memory_mb, market_for, run_backtest, run_backtest_with, run_market,
    start_kernel,
};
pub use drivers::paper::{PaperSession, StepUnit};
pub use hasher::{OutputHasher, hash_events};
pub use kernel::Kernel;
pub use schedule::SCAN_INTERVAL_MIN;
pub use view::KernelView;

/// `tracing` target of the per-stage spans (`broker`, `manage`, `features`, `screen`, `infer`, `propose`,
/// `allocate`, `gate`, `checkpoints`, `session_open`, `session_close`, `limits`). The shell times them for
/// `/metrics` and `artha backtest --timing`; the kernel itself reads no clock (docs/02 §12).
pub const STAGE_TARGET: &str = "artha_engine::stage";

/// `tracing` target of the output-event log lines: the decision chain at `debug`, the rest at `trace`.
pub const EVENT_TARGET: &str = "artha_engine::event";

/// Opens the span of one pipeline stage (see [`STAGE_TARGET`]); the guard closes it.
macro_rules! stage {
    ($name:literal) => {
        tracing::debug_span!(target: "artha_engine::stage", $name).entered()
    };
}
pub(crate) use stage;
