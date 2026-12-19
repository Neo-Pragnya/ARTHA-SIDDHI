//! `artha-portfolio` — ledger, positions, capital buckets, sizing and the allocator.
//!
//! Kind: pure. See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule.
//! The public surface is filled in by this crate's work package.
#![cfg_attr(test, allow(clippy::float_cmp))]
