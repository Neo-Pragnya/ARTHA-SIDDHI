//! `artha-market` — market provider trait, the synthetic market, scenarios, truth labels and calendar data.
//!
//! Kind: no I/O in Phase 1. See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule.
//! The public surface is filled in by this crate's work package.
#![cfg_attr(test, allow(clippy::float_cmp))]
