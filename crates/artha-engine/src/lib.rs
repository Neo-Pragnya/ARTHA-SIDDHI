//! `artha-engine` — the kernel: wiring of the pipeline stages, scheduling by virtual time, run and backtest drivers.
//!
//! Kind: deterministic kernel; no I/O, no async, no wall clock. See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule.
//! The public surface is filled in by this crate's work package.
#![cfg_attr(test, allow(clippy::float_cmp))]
