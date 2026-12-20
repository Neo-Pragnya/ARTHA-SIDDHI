//! `artha-strategy` — strategy trait, registry and playbooks that turn inference into trade plans (docs/08).
//!
//! Kind: pure. See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule.
//! Strategies never size, check limits or place orders. Entry points: [`Registry::from_config`],
//! [`Registry::eligible`], [`Strategy::propose`], [`Strategy::invalidated`], [`common_rules`],
//! [`cap_per_scan`].
#![cfg_attr(test, allow(clippy::float_cmp))]

pub mod build;
pub mod context;
mod params;
pub mod playbooks;
pub mod registry;
pub mod rules;

pub use build::{ceil_tick, floor_tick, round_tick, tick};
pub use context::{PlanDraft, Proposal, Strategy, StrategyContext};
pub use registry::{Registry, RegistryEntry, UNAVAILABLE, Unavailable};
pub use rules::{Verdict, cap_per_scan, common_rules, data_rejection, edge_check, plan_checks, pre_checks};

#[cfg(test)]
mod tests;
