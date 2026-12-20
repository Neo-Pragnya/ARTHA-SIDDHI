//! `artha-core` — the shared contract of ARTHA SIDDHI (docs/03): identifiers, time, money, market data,
//! features, screener and inference results, plans, risk, orders, ledger, trades, events, runs,
//! configuration and evaluation types, the trading calendar and `CoreError`.
//!
//! No I/O, no wall clock. Wire rules (docs/03 §1): snake_case fields and enum values, data-carrying enums
//! internally tagged with `"type"`, `Ts` as RFC 3339 UTC with milliseconds, `Money` as dollars,
//! missing values as `null` (never `NaN`).
#![cfg_attr(test, allow(clippy::float_cmp, clippy::unwrap_used, clippy::expect_used))]

pub mod calendar;
pub mod config;
pub mod cost;
pub mod error;
pub mod eval;
pub mod events;
pub mod features;
pub mod ids;
pub mod inference;
pub mod ledger;
pub mod market;
pub mod money;
pub mod num;
pub mod order;
pub mod plan;
pub mod prelude;
pub mod risk;
pub mod run;
pub mod screener;
pub mod time;
pub mod trade;
pub mod truth;

#[cfg(any(test, feature = "samples"))]
#[allow(clippy::expect_used)] // test builders: fixed literals that always parse
pub mod samples;

pub use error::CoreError;

#[cfg(test)]
mod wire_tests;
