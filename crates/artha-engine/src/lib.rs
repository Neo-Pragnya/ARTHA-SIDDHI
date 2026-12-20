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
    RunOutcome, market_for, run_backtest, run_backtest_with, run_market, start_kernel,
};
pub use drivers::paper::{PaperSession, StepUnit};
pub use hasher::{OutputHasher, hash_events};
pub use kernel::Kernel;
pub use schedule::SCAN_INTERVAL_MIN;
pub use view::KernelView;
