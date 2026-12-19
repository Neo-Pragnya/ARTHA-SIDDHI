//! `artha-screener` — eligibility, ranking and screener candidates (docs/06 §6).
//!
//! Kind: pure. See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule.
//! Entry points: [`scan`] over a universe of [`ScanInput`]s, [`evaluate`] for one symbol.
#![cfg_attr(test, allow(clippy::float_cmp))]

pub mod config;
pub mod eligibility;
pub mod scan;
pub mod score;

pub use config::{ScoreWeights, ScreenerConfig};
pub use eligibility::rejections;
pub use scan::{ScanInput, evaluate, scan};
pub use score::{is_early_session, ramp, score, sigma_day, tags};

#[cfg(test)]
mod tests;
