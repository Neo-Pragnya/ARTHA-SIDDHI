//! `artha-portfolio` — ledger, positions, capital buckets, sizing and the allocator (docs/09 §1–4).
//!
//! Kind: pure. See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule.
//! All cash arithmetic is integer [`Money`](artha_core::money::Money); share quantities are whole
//! and always rounded down. [`PortfolioView`] is the borrowed read model that the allocator here and
//! the gate in `artha-risk` both take.
#![cfg_attr(test, allow(clippy::float_cmp))]

mod allocate;
mod arith;
mod buckets;
mod error;
mod ledger;
mod portfolio;
mod positions;
mod sizing;
mod view;

pub use allocate::allocate;
pub use buckets::{Buckets, envelope};
pub use error::{LedgerError, PortfolioError};
pub use ledger::{Ledger, PendingSettlement, replay};
pub use portfolio::Portfolio;
pub use positions::{EntryMeta, FillResult, Positions, position_risk};
pub use sizing::{
    Liquidity, entry_kind, entry_px, growth_fraction, liquidity_bound, reservation_amount, size_plan,
    unit_cost,
};
pub use view::{PortfolioView, WorkingEntry};
