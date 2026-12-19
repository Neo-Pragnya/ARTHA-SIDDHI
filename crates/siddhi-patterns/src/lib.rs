//! `siddhi-patterns` — intraday and multi-day pattern hypotheses and the pump-pattern flag.
//!
//! Kind: pure. See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule.
//!
//! - [`DayTypeFilter`]: matched-filter bank of 81 drift templates on the 5-minute grid, with the
//!   tempered day-type posterior, best template per class and posterior-mean drift path (docs/07 §4).
//! - [`label_day`]: the retrospective full-day label (docs/07 §4.4).
//! - [`episode_scores`]: the six multi-day episode hypotheses (docs/07 §5).
//! - [`pump_risk`]: the Phase 1 pump-pattern risk score (docs/06 §6.4).
#![cfg_attr(test, allow(clippy::float_cmp))]

pub mod episodes;
pub mod filter;
pub mod hypotheses;
pub mod labeller;
pub mod pump;
pub mod ramp;
pub mod templates;

pub use episodes::episode_scores;
pub use filter::{DayTypeFilter, log_sum_exp, prob_of};
pub use hypotheses::{day_type_hypotheses, day_type_prior};
pub use labeller::{SessionShape, label_day};
pub use pump::pump_risk;
pub use ramp::ramp;
pub use templates::{BANK, STEPS, Template, TemplateBank};
