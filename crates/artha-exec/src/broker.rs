//! The broker contract (docs/10 §1): the trait, its events and the liquidity inputs of the cost model.

use artha_core::ids::{OrderId, SymbolId};
use artha_core::market::{Bar, Halt, Quote};
use artha_core::order::{Fill, Order, OrderIntent};
use artha_core::time::Ts;
use std::collections::BTreeMap;

/// What a broker reports: an order changed, or an execution happened.
#[derive(Debug, Clone, PartialEq)]
pub enum BrokerEvent {
    /// The order after a change (activation, quantity, fill, cancellation, expiry).
    Updated(Order),
    /// An execution; always followed by the `Updated` of its order.
    Filled(Fill),
}

impl BrokerEvent {
    /// The order this event is about.
    pub fn order_id(&self) -> OrderId {
        match self {
            Self::Updated(o) => o.id,
            Self::Filled(f) => f.order,
        }
    }
}

/// Daily volatility and average volume per symbol, the inputs of the impact law (docs/10 §4).
pub trait LiquidityLookup {
    /// Daily volatility as a decimal (σ_d, e.g. 0.03), if known.
    fn sigma_day(&self, symbol: SymbolId) -> Option<f64>;
    /// 20-session average daily volume, shares, if known.
    fn adv20(&self, symbol: SymbolId) -> Option<f64>;
}

/// A lookup that knows nothing: every fill has zero impact.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoImpact;

impl LiquidityLookup for NoImpact {
    fn sigma_day(&self, _symbol: SymbolId) -> Option<f64> {
        None
    }
    fn adv20(&self, _symbol: SymbolId) -> Option<f64> {
        None
    }
}

/// A fixed table of `(sigma_day, adv20)` per symbol.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LiquidityTable(pub BTreeMap<SymbolId, (f64, f64)>);

impl LiquidityTable {
    /// Sets `sigma_day` (decimal) and `adv20` (shares) for a symbol.
    pub fn set(&mut self, symbol: SymbolId, sigma_day: f64, adv20: f64) {
        self.0.insert(symbol, (sigma_day, adv20));
    }
}

impl LiquidityLookup for LiquidityTable {
    fn sigma_day(&self, symbol: SymbolId) -> Option<f64> {
        self.0.get(&symbol).map(|x| x.0)
    }
    fn adv20(&self, symbol: SymbolId) -> Option<f64> {
        self.0.get(&symbol).map(|x| x.1)
    }
}

/// A broker: the paper simulator in Phase 1, a real adapter in the shell later (docs/10 §1).
pub trait Broker {
    /// Accept an intent. The order starts as `New`, or `Held` if its parent has not filled;
    /// an invalid intent gives a `Rejected` order; a key already seen returns the existing order.
    fn submit(&mut self, intent: OrderIntent, now: Ts) -> Order;
    /// Cancel a non-terminal order; `None` if it is unknown or already terminal. Cascaded
    /// changes (held children) are collected by [`Broker::take_events`].
    fn cancel(&mut self, order: OrderId, reason: &str, now: Ts) -> Option<Order>;
    /// Expire the order (and its held children) at the first minute close at or after `at`
    /// (plan expiry). Returns false for an unknown or terminal order.
    fn set_expiry(&mut self, order: OrderId, at: Ts) -> bool;
    /// Advance by one minute close. Appends order updates and fills in `OrderId` order.
    fn on_minute(
        &mut self,
        ts: Ts,
        bars: &[(SymbolId, Bar)],
        quotes: &[(SymbolId, Quote)],
        liq: &dyn LiquidityLookup,
        out: &mut Vec<BrokerEvent>,
    );
    /// A halt starts (`end = None`) or ends.
    fn on_halt(&mut self, halt: &Halt);
    /// Session close: `Day` orders expire (a working protective stop is carried with its position).
    fn on_session_close(&mut self, ts: Ts, out: &mut Vec<BrokerEvent>);
    /// Moves the events caused by `submit` and `cancel` other than the returned order into `out`.
    fn take_events(&mut self, out: &mut Vec<BrokerEvent>);
    /// Non-terminal orders (`Held`, `New`, `PartiallyFilled`) in `OrderId` order.
    fn working(&self) -> &[Order];
    /// Any order this broker has seen.
    fn order(&self, id: OrderId) -> Option<&Order>;
}
