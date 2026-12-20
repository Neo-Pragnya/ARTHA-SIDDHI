//! Cash, ledger, positions, buckets and the portfolio snapshot (docs/03 §7).

use crate::ids::{FillId, OrderId, PlanId, SymbolId};
use crate::money::Money;
use crate::time::{BucketId, TradingDay, Ts};
use serde::{Deserialize, Serialize};

/// Cash split by settlement state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CashState {
    /// Settled cash.
    pub settled: Money,
    /// Sale proceeds not yet settled.
    pub unsettled: Money,
    /// Settled cash reserved for working buy orders.
    pub reserved: Money,
}

impl CashState {
    /// Cash available for new orders: `settled − reserved`.
    pub fn available(&self) -> Money {
        self.settled - self.reserved
    }
}

/// Kind of a ledger entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum LedgerKind {
    /// Opening deposit.
    Deposit,
    /// Purchase.
    Buy,
    /// Sale.
    Sell,
    /// Fee.
    Fee,
    /// Reservation for a working buy.
    Reserve,
    /// Release of a reservation.
    Release,
    /// Settlement of earlier proceeds.
    Settle,
}

/// One change to cash; replaying all entries reproduces the cash state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LedgerEntry {
    /// Sequence number in the run.
    pub seq: u64,
    /// Time.
    pub ts: Ts,
    /// Kind.
    pub kind: LedgerKind,
    /// Symbol, if any.
    pub symbol: Option<SymbolId>,
    /// Fill, if any.
    pub fill: Option<FillId>,
    /// Order, if any.
    pub order: Option<OrderId>,
    /// Change of settled cash.
    pub d_settled: Money,
    /// Change of unsettled cash.
    pub d_unsettled: Money,
    /// Change of reserved cash.
    pub d_reserved: Money,
    /// Cash state after the entry.
    pub after: CashState,
    /// Settlement day of unsettled proceeds.
    pub settles_on: Option<TradingDay>,
}

/// An open (or just closed, `qty = 0`) position.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Position {
    /// Symbol.
    pub symbol: SymbolId,
    /// Shares; 0 = closed.
    pub qty: i64,
    /// Average entry price, dollars.
    pub avg_px: f64,
    /// Cost basis.
    pub cost: Money,
    /// Open time.
    pub opened: Ts,
    /// Plan, if any.
    pub plan: Option<PlanId>,
    /// Capital bucket.
    pub bucket: BucketId,
    /// Current stop, if any.
    pub stop_px: Option<f64>,
    /// Last price, dollars.
    pub last_px: f64,
    /// Unrealised result.
    pub unrealized: Money,
    /// Realised result.
    pub realized: Money,
    /// Best price seen while open.
    pub mfe_px: f64,
    /// Worst price seen while open.
    pub mae_px: f64,
}

/// State of one capital bucket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BucketState {
    /// Bucket.
    pub id: BucketId,
    /// Enabled by policy.
    pub enabled: bool,
    /// Weight of equity.
    pub weight: f64,
    /// Capital envelope.
    pub envelope: Money,
    /// Capital in open positions.
    pub used: Money,
    /// Capital reserved for working entries.
    pub reserved: Money,
    /// Open risk.
    pub open_risk: Money,
    /// Realised result today.
    pub realized_day: Money,
}

/// Kill switch state.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum KillState {
    /// Trading allowed.
    Armed,
    /// No new entries.
    Engaged {
        /// Why.
        reason: String,
        /// When.
        at: Ts,
    },
}

impl KillState {
    /// True when engaged.
    pub fn is_engaged(&self) -> bool {
        matches!(self, Self::Engaged { .. })
    }
}

/// Sale proceeds that settle on one trading day (docs/09 §2): the sum of every unsettled sale due then.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SettlementDue {
    /// Trading day on which the amount becomes settled cash.
    pub settle_day: TradingDay,
    /// Net proceeds due that day.
    pub amount: Money,
}

/// Portfolio at one instant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PortfolioSnapshot {
    /// Time.
    pub as_of: Ts,
    /// Cash.
    pub cash: CashState,
    /// Equity: settled + unsettled + market value of positions.
    pub equity: Money,
    /// Gross exposure.
    pub gross_exposure: Money,
    /// Result today.
    pub day_pnl: Money,
    /// Realised result today.
    pub realized_day: Money,
    /// Unrealised result.
    pub unrealized: Money,
    /// Highest equity seen.
    pub peak_equity: Money,
    /// Drawdown from peak as a decimal (0.05 = 5%).
    pub drawdown: f64,
    /// Open positions.
    pub open_positions: u32,
    /// Open risk.
    pub open_risk: Money,
    /// Buckets.
    pub buckets: Vec<BucketState>,
    /// Kill switch.
    pub kill: KillState,
    /// Unsettled sale proceeds by settlement day, ascending; their sum is `cash.unsettled`.
    #[serde(default)]
    pub pending_settlements: Vec<SettlementDue>,
}
