//! Query filters, one per list endpoint of docs/04. `None` fields do not filter.

use artha_core::calendar::et_instant;
use artha_core::ids::SymbolId;
use artha_core::ledger::LedgerKind;
use artha_core::order::OrderStatus;
use artha_core::plan::{AbstainCode, PlanStatus};
use artha_core::risk::RiskCode;
use artha_core::run::{RunMode, RunStatus};
use artha_core::time::{BucketId, TradingDay, Ts};
use artha_core::trade::ExitReason;

/// `GET /runs?mode=&status=`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunFilter {
    /// Run mode.
    pub mode: Option<RunMode>,
    /// Run status.
    pub status: Option<RunStatus>,
}

/// Which plans a plan list returns by `shadow_reason` (docs/04 §6).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ShadowFilter {
    /// Real plans only (`shadow_reason` is null).
    #[default]
    Exclude,
    /// Shadow plans only (statuses `shadow` and `superseded`).
    Only,
    /// Both.
    Include,
}

/// `GET /runs/{id}/plans?status=&strategy=&bucket=&symbol=&shadow=&day=`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlanFilter {
    /// Current plan status.
    pub status: Option<PlanStatus>,
    /// Real plans, shadow plans or both (default: real only).
    pub shadow: ShadowFilter,
    /// Strategy id.
    pub strategy: Option<String>,
    /// Bucket.
    pub bucket: Option<BucketId>,
    /// Symbol.
    pub symbol: Option<SymbolId>,
    /// Plans created on this America/New_York calendar day.
    pub day: Option<TradingDay>,
}

/// `GET /runs/{id}/abstentions?strategy=&code=&day=`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AbstentionFilter {
    /// Strategy id.
    pub strategy: Option<String>,
    /// Abstention code.
    pub code: Option<AbstainCode>,
    /// Abstentions timed on this America/New_York calendar day.
    pub day: Option<TradingDay>,
}

/// `GET /runs/{id}/fills?symbol=`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FillFilter {
    /// Symbol.
    pub symbol: Option<SymbolId>,
}

/// The half-open millisecond range `[00:00, next 00:00)` of a day in America/New_York.
pub(crate) fn day_bounds(day: TradingDay) -> (i64, i64) {
    (et_instant(day, 0, 0).0, et_instant(day.succ(), 0, 0).0)
}

/// `GET /runs/{id}/decisions?approved=&code=`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecisionFilter {
    /// Approved or rejected.
    pub approved: Option<bool>,
    /// Decisions in which this check failed.
    pub code: Option<RiskCode>,
}

/// `GET /runs/{id}/orders?status=&symbol=`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OrderFilter {
    /// Order status.
    pub status: Option<OrderStatus>,
    /// Symbol.
    pub symbol: Option<SymbolId>,
}

/// `GET /runs/{id}/ledger?kind=`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LedgerFilter {
    /// Entry kind.
    pub kind: Option<LedgerKind>,
}

/// `GET /runs/{id}/trades?strategy=&bucket=&exit_reason=&symbol=`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TradeFilter {
    /// Strategy id (trades without a strategy are manual).
    pub strategy: Option<String>,
    /// Bucket.
    pub bucket: Option<BucketId>,
    /// Exit reason.
    pub exit_reason: Option<ExitReason>,
    /// Symbol.
    pub symbol: Option<SymbolId>,
}

/// An inclusive time range `?from=&to=`; open ends are unbounded.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TimeRange {
    /// Earliest time, inclusive.
    pub from: Option<Ts>,
    /// Latest time, inclusive.
    pub to: Option<Ts>,
}

impl TimeRange {
    /// Everything.
    pub const ALL: TimeRange = TimeRange { from: None, to: None };

    /// Lower and upper bounds in milliseconds.
    pub(crate) fn bounds(self) -> (i64, i64) {
        (
            self.from.map_or(i64::MIN, |t| t.0),
            self.to.map_or(i64::MAX, |t| t.0),
        )
    }
}

/// `GET /runs/{id}/portfolio/history?every=5m|session|day` (`day` reads the session-close rows).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PortfolioEvery {
    /// Every stored row (one per 5 virtual minutes plus session closes).
    #[default]
    FiveMinutes,
    /// Session-close rows only.
    Session,
}
