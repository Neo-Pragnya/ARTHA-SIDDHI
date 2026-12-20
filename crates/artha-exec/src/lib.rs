//! `artha-exec` — broker trait, order state machine, the paper broker and its fill model.
//!
//! Kind: pure. See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule,
//! and `docs/10-paper-execution.md` for the rules implemented here.
#![cfg_attr(test, allow(clippy::float_cmp, clippy::unwrap_used, clippy::expect_used))]

pub mod broker;
pub mod halts;
pub mod paper;
pub mod rules;
pub mod shadow;

pub use broker::{Broker, BrokerEvent, LiquidityLookup, LiquidityTable, NoImpact};
pub use halts::HaltBook;
pub use paper::PaperBroker;
pub use shadow::ShadowTracker;
