//! Wire items that carry the ticker beside the numeric symbol id (docs/04 §6–8), the run list item with
//! its headline result, and the acknowledgement of a manual order. Each wraps a core type unchanged
//! (`#[serde(flatten)]`) and adds fields; the core types stay as docs/03 defines them.

use artha_core::ids::SymbolId;
use artha_core::ledger::Position;
use artha_core::market::Universe;
use artha_core::money::Money;
use artha_core::order::{Fill, Order};
use artha_core::plan::TradePlan;
use artha_core::risk::{AllocationDecision, SizingBound};
use artha_core::run::RunInfo;
use artha_core::time::Ts;
use artha_core::trade::Trade;
use serde::{Deserialize, Serialize};

/// The ticker of `s` in `u`; `"#<id>"` when the universe has no such symbol (never for kernel output).
pub fn ticker_of(u: &Universe, s: SymbolId) -> String {
    u.get(s).map_or_else(|| format!("#{}", s.0), |i| i.ticker.clone())
}

/// A plan as `GET …/plans` lists it: the plan, its ticker and its latest allocation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PlanItem {
    /// The plan.
    #[serde(flatten)]
    pub plan: TradePlan,
    /// Ticker of `symbol`.
    pub ticker: String,
    /// Shares of the latest allocation (0 = not funded); `null` when the plan was never sized
    /// (shadow plans, plans not reached by allocation).
    pub qty: Option<i64>,
    /// The bound that set `qty`; `null` with `qty`.
    pub binding: Option<SizingBound>,
}

impl PlanItem {
    /// The item of `plan` with its latest allocation.
    pub fn new(u: &Universe, plan: TradePlan, alloc: Option<&AllocationDecision>) -> Self {
        Self {
            ticker: ticker_of(u, plan.symbol),
            qty: alloc.map(|a| a.qty),
            binding: alloc.map(|a| a.binding),
            plan,
        }
    }
}

/// An order with its ticker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct OrderItem {
    /// The order (`intent.client_ref` carries a manual order's reference).
    #[serde(flatten)]
    pub order: Order,
    /// Ticker of `intent.symbol`.
    pub ticker: String,
}

impl OrderItem {
    /// The item of `order`.
    pub fn new(u: &Universe, order: Order) -> Self {
        Self {
            ticker: ticker_of(u, order.intent.symbol),
            order,
        }
    }
}

/// A fill with its ticker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct FillItem {
    /// The fill.
    #[serde(flatten)]
    pub fill: Fill,
    /// Ticker of `symbol`.
    pub ticker: String,
}

impl FillItem {
    /// The item of `fill`.
    pub fn new(u: &Universe, fill: Fill) -> Self {
        Self {
            ticker: ticker_of(u, fill.symbol),
            fill,
        }
    }
}

/// A closed trade with its ticker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct TradeItem {
    /// The trade.
    #[serde(flatten)]
    pub trade: Trade,
    /// Ticker of `symbol`.
    pub ticker: String,
}

impl TradeItem {
    /// The item of `trade`.
    pub fn new(u: &Universe, trade: Trade) -> Self {
        Self {
            ticker: ticker_of(u, trade.symbol),
            trade,
        }
    }
}

/// An open position with its ticker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PositionItem {
    /// The position.
    #[serde(flatten)]
    pub position: Position,
    /// Ticker of `symbol`.
    pub ticker: String,
}

impl PositionItem {
    /// The item of `position`.
    pub fn new(u: &Universe, position: Position) -> Self {
        Self {
            ticker: ticker_of(u, position.symbol),
            position,
        }
    }
}

/// One entry of `GET /runs`: the run record with its headline result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RunListItem {
    /// The run.
    #[serde(flatten)]
    pub info: RunInfo,
    /// Equity minus starting equity at the latest session close (`null` before the first close).
    pub net_pnl: Option<Money>,
    /// Closed trades at the latest session close (`null` before the first close).
    pub trades: Option<u32>,
}

/// `202` response of `POST /runs/{id}/orders`: the command acknowledgement and the order's reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ManualOrderAck {
    /// Always true.
    pub accepted: bool,
    /// The clock after which the command applies (`null` before the first step).
    pub applies_after: Option<Ts>,
    /// Server-generated reference (`mo-<n>`, unique within the run); the `RiskDecision` and the orders
    /// the command produces carry it (`client_ref`, `intent.client_ref`).
    pub client_ref: String,
}
