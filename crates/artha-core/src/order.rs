//! Order types: intents, orders and fills (docs/03 §7).

use crate::ids::{DecisionId, FillId, IntentId, OrderId, PlanId, SymbolId};
use crate::money::Money;
use crate::run::Environment;
use crate::time::Ts;
use serde::{Deserialize, Serialize};

/// Buy or sell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum OrderSide {
    /// Buy.
    Buy,
    /// Sell.
    Sell,
}

impl OrderSide {
    /// +1 for buys, −1 for sells.
    pub fn sign(self) -> i64 {
        match self {
            Self::Buy => 1,
            Self::Sell => -1,
        }
    }
}

/// Order type.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OrderKind {
    /// Market.
    Market,
    /// Limit.
    Limit {
        /// Limit price.
        px: f64,
    },
    /// Stop (becomes market when triggered).
    Stop {
        /// Stop price.
        px: f64,
    },
    /// Stop-limit.
    StopLimit {
        /// Stop price.
        stop: f64,
        /// Limit price.
        limit: f64,
    },
}

/// Time in force.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Tif {
    /// Until the end of the regular session.
    Day,
    /// Immediate or cancel.
    Ioc,
}

/// Purpose of an order within a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum OrderRole {
    /// Opens the position.
    Entry,
    /// Protective stop.
    StopLoss,
    /// Profit target.
    TakeProfit,
    /// Any other exit.
    Exit,
}

/// An approved instruction to the broker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct OrderIntent {
    /// Intent id.
    pub id: IntentId,
    /// Idempotency key: `"{run}:{plan or 'm'}:{role}:{n}"`.
    pub key: String,
    /// Plan, if any.
    pub plan: Option<PlanId>,
    /// Approving risk decision.
    pub decision: DecisionId,
    /// Symbol.
    pub symbol: SymbolId,
    /// Side.
    pub side: OrderSide,
    /// Shares.
    pub qty: i64,
    /// Order type.
    pub kind: OrderKind,
    /// Time in force.
    pub tif: Tif,
    /// Role.
    pub role: OrderRole,
    /// Children are held until the parent fills.
    pub parent: Option<IntentId>,
    /// Orders sharing a group cancel each other on fill.
    pub oco: Option<u64>,
    /// Environment.
    pub env: Environment,
    /// Creation time.
    pub created: Ts,
    /// The manual order's `client_ref` (docs/04 §7); `None` for orders of plans and exits by rule.
    #[serde(default)]
    pub client_ref: Option<String>,
}

/// Order state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    /// Waiting for its parent to fill.
    Held,
    /// Working.
    New,
    /// Partly filled, still working.
    PartiallyFilled,
    /// Completely filled.
    Filled,
    /// Cancelled.
    Cancelled,
    /// Rejected by the broker.
    Rejected,
    /// Expired.
    Expired,
}

impl OrderStatus {
    /// True for states that never change again.
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Filled | Self::Cancelled | Self::Rejected | Self::Expired
        )
    }
}

/// An order at the broker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Order {
    /// Order id.
    pub id: OrderId,
    /// The intent it carries.
    pub intent: OrderIntent,
    /// State.
    pub status: OrderStatus,
    /// Shares filled.
    pub filled_qty: i64,
    /// Average fill price, dollars.
    pub avg_px: f64,
    /// Creation time.
    pub created: Ts,
    /// Last change.
    pub updated: Ts,
    /// Why cancelled, rejected or expired.
    pub reason: Option<String>,
}

/// A (partial) execution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Fill {
    /// Fill id.
    pub id: FillId,
    /// Order.
    pub order: OrderId,
    /// Symbol.
    pub symbol: SymbolId,
    /// Side.
    pub side: OrderSide,
    /// Shares.
    pub qty: i64,
    /// Price, dollars.
    pub px: f64,
    /// Fees.
    pub fees: Money,
    /// Time.
    pub ts: Ts,
    /// Mid at decision time for entries; trigger price for stops.
    pub ref_px: f64,
    /// Signed slippage in basis points, positive = worse than `ref_px`.
    pub slippage_bps: f64,
}
