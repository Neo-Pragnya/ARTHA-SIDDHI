//! `artha-risk` — the deterministic risk gate, limits and the kill switch (docs/09 §5).
//!
//! Kind: pure. See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule.
//! The gate reads numbers only: a [`PortfolioView`](artha_portfolio::PortfolioView) (the one item
//! used from `artha-portfolio`), a [`MarketView`] and the policy. Its cash and exposure arithmetic
//! is its own, so it checks the allocator rather than trusting it.
#![cfg_attr(test, allow(clippy::float_cmp))]

mod gate;
mod input;
mod limits;
mod state;

pub use gate::{MISSING, evaluate};
pub use input::{ExitOrder, GateInput, GateSubject, ManualEntry, MarketView};
pub use limits::{LimitAction, check_limits, engage_kill, invariant_failed};
pub use state::{GateState, ORDER_RATE_WINDOW_MS};
