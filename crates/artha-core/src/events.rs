//! Kernel input events, commands and output events (docs/03 §8).

use crate::eval::EvalSummary;
use crate::ids::{EventSeq, OrderId, PlanId, SymbolId};
use crate::inference::{InferenceResult, MarketRegime};
use crate::ledger::{KillState, LedgerEntry, PortfolioSnapshot, Position};
use crate::market::{Bar, CatalystItem, Halt, Quote};
use crate::order::{Fill, Order, OrderIntent, OrderKind, OrderSide};
use crate::plan::{Abstention, PlanStatus, StrategyRef, TradePlan};
use crate::risk::{AllocationDecision, RiskDecision};
use crate::screener::ScreenerCandidate;
use crate::time::{BucketId, TradingDay, Ts};
use crate::trade::{PlanResolution, Trade};
use serde::{Deserialize, Serialize};

/// An event the kernel consumes. Events arrive ordered by [`InputEvent::order_key`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InputEvent {
    /// Session open: settlement, daily resets.
    SessionOpen {
        /// Trading day.
        day: TradingDay,
        /// Time.
        ts: Ts,
    },
    /// One-minute close for the universe; `ts` is the close time; bars sorted by `SymbolId`.
    MinuteClose {
        /// Close time.
        ts: Ts,
        /// Bars by symbol.
        bars: Vec<(SymbolId, Bar)>,
        /// Latest quotes by symbol.
        quotes: Vec<(SymbolId, Quote)>,
    },
    /// A halt starts or ends.
    HaltChange {
        /// The halt.
        halt: Halt,
    },
    /// A catalyst item is published.
    Catalyst {
        /// The item.
        item: CatalystItem,
    },
    /// Session close: daily features, evaluation roll-up.
    SessionClose {
        /// Trading day.
        day: TradingDay,
        /// Time.
        ts: Ts,
    },
    /// A user command, applied at a step boundary.
    Command {
        /// Time it applies.
        ts: Ts,
        /// The command.
        cmd: Command,
    },
}

impl InputEvent {
    /// The event time: `ts` field, the halt's end when known (otherwise its start), or the item's publication time.
    pub fn ts(&self) -> Ts {
        match self {
            Self::SessionOpen { ts, .. }
            | Self::MinuteClose { ts, .. }
            | Self::SessionClose { ts, .. }
            | Self::Command { ts, .. } => *ts,
            Self::HaltChange { halt } => halt.end.unwrap_or(halt.start),
            Self::Catalyst { item } => item.ts,
        }
    }

    /// Rank among events with the same `ts`:
    /// `SessionOpen` < `HaltChange` < `Catalyst` < `MinuteClose` < `Command` < `SessionClose`.
    pub fn tie_rank(&self) -> u8 {
        match self {
            Self::SessionOpen { .. } => 0,
            Self::HaltChange { .. } => 1,
            Self::Catalyst { .. } => 2,
            Self::MinuteClose { .. } => 3,
            Self::Command { .. } => 4,
            Self::SessionClose { .. } => 5,
        }
    }

    /// The symbol an event concerns, if exactly one.
    pub fn symbol(&self) -> Option<SymbolId> {
        match self {
            Self::HaltChange { halt } => Some(halt.symbol),
            Self::Catalyst { item } => Some(item.symbol),
            _ => None,
        }
    }

    /// Total order key `(ts, kind rank, symbol)` of docs/02 §3 rule 2.
    pub fn order_key(&self) -> (Ts, u8, Option<SymbolId>) {
        (self.ts(), self.tie_rank(), self.symbol())
    }
}

/// A user command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// Place a manual order.
    ManualOrder {
        /// Symbol.
        symbol: SymbolId,
        /// Side.
        side: OrderSide,
        /// Shares.
        qty: i64,
        /// Order type.
        kind: OrderKind,
        /// Protective stop, if any.
        stop_px: Option<f64>,
        /// Server-generated reference returned by `POST /orders`; the risk decision and the orders
        /// that follow carry it (docs/04 §7).
        #[serde(default)]
        client_ref: Option<String>,
    },
    /// Cancel an order.
    CancelOrder {
        /// Order.
        order: OrderId,
    },
    /// Close a position at market.
    ClosePosition {
        /// Symbol.
        symbol: SymbolId,
    },
    /// Engage or re-arm the kill switch.
    KillSwitch {
        /// True to engage.
        engage: bool,
        /// Reason.
        reason: String,
    },
    /// Enable or disable a strategy.
    SetStrategyEnabled {
        /// Strategy id.
        id: String,
        /// Enabled.
        enabled: bool,
    },
}

/// An event the kernel emits, with its position in the run's stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct OutputEvent {
    /// Position in the stream.
    pub seq: EventSeq,
    /// Virtual time.
    pub ts: Ts,
    /// Payload.
    pub body: OutputBody,
}

/// Payload of an output event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OutputBody {
    /// Invalid input was skipped.
    DataFault {
        /// Symbol, if any.
        symbol: Option<SymbolId>,
        /// Stable code.
        code: String,
        /// Detail.
        detail: String,
    },
    /// Market regime.
    RegimeUpdated(MarketRegime),
    /// Screener scan: eligible ranked first, then rejected, capped by config.
    ScreenerUpdated {
        /// Candidates.
        candidates: Vec<ScreenerCandidate>,
    },
    /// Inference for one symbol.
    InferenceUpdated(InferenceResult),
    /// A new plan.
    PlanProposed(TradePlan),
    /// A plan changed status.
    PlanStatusChanged {
        /// Plan.
        plan: PlanId,
        /// New status.
        status: PlanStatus,
        /// Why.
        reason: Option<String>,
    },
    /// A strategy abstained.
    Abstained(Abstention),
    /// Allocation result.
    AllocationDecided(AllocationDecision),
    /// Risk gate result.
    RiskDecided(RiskDecision),
    /// An order intent.
    IntentCreated(OrderIntent),
    /// An order changed.
    OrderUpdated(Order),
    /// A fill.
    Filled(Fill),
    /// A ledger entry.
    Ledger(LedgerEntry),
    /// A position changed (`qty = 0` = closed).
    PositionUpdated(Position),
    /// Portfolio snapshot (at most once per step).
    Portfolio(PortfolioSnapshot),
    /// A trade closed.
    TradeClosed(Trade),
    /// A plan's shadow resolution.
    PlanResolved(PlanResolution),
    /// The active bucket changed.
    BucketChanged {
        /// Previous bucket.
        from: Option<BucketId>,
        /// New bucket.
        to: Option<BucketId>,
    },
    /// Kill switch changed (struct variant: `KillState` is itself tagged; see contract-changes.md).
    KillSwitchChanged {
        /// New state.
        kill: KillState,
    },
    /// End-of-session evaluation.
    SessionSummary {
        /// Trading day.
        day: TradingDay,
        /// Summary.
        summary: EvalSummary,
    },
    /// The burn-in sessions are over (docs/11 §8); emitted first in the reported stream.
    BurnInDone(BurnInSummary),
}

/// What the burn-in sessions before the first reported session produced (docs/11 §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BurnInSummary {
    /// Burn-in sessions stepped.
    pub sessions: u32,
    /// Shadow plans made (all with `shadow_reason = burn_in`).
    pub plans: u32,
    /// Of those, plans whose entry condition was met.
    pub entered: u32,
    /// Of those, plans resolved (entered or not).
    pub resolved: u32,
    /// Entered cases by strategy, sorted by strategy.
    pub by_strategy: Vec<StrategyCases>,
}

/// Entered burn-in cases of one strategy and how they ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct StrategyCases {
    /// Strategy.
    pub strategy: StrategyRef,
    /// Entered cases.
    pub entered: u32,
    /// Ended at the target.
    pub target: u32,
    /// Ended at the stop.
    pub stop: u32,
    /// Ended at the time stop.
    pub timeout: u32,
}

impl OutputBody {
    /// The snake_case `type` tag of this body.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::DataFault { .. } => "data_fault",
            Self::RegimeUpdated(_) => "regime_updated",
            Self::ScreenerUpdated { .. } => "screener_updated",
            Self::InferenceUpdated(_) => "inference_updated",
            Self::PlanProposed(_) => "plan_proposed",
            Self::PlanStatusChanged { .. } => "plan_status_changed",
            Self::Abstained(_) => "abstained",
            Self::AllocationDecided(_) => "allocation_decided",
            Self::RiskDecided(_) => "risk_decided",
            Self::IntentCreated(_) => "intent_created",
            Self::OrderUpdated(_) => "order_updated",
            Self::Filled(_) => "filled",
            Self::Ledger(_) => "ledger",
            Self::PositionUpdated(_) => "position_updated",
            Self::Portfolio(_) => "portfolio",
            Self::TradeClosed(_) => "trade_closed",
            Self::PlanResolved(_) => "plan_resolved",
            Self::BucketChanged { .. } => "bucket_changed",
            Self::KillSwitchChanged { .. } => "kill_switch_changed",
            Self::SessionSummary { .. } => "session_summary",
            Self::BurnInDone(_) => "burn_in_done",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples;

    #[test]
    fn tie_order_is_fixed() {
        let mut evs = samples::input_events_same_ts();
        evs.reverse();
        evs.sort_by_key(InputEvent::order_key);
        let ranks: Vec<u8> = evs.iter().map(InputEvent::tie_rank).collect();
        assert_eq!(ranks, vec![0, 1, 2, 2, 3, 4, 5]);
        // Two catalysts at the same ts are ordered by symbol.
        let syms: Vec<_> = evs.iter().filter_map(InputEvent::symbol).collect();
        assert!(syms.windows(2).skip(1).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn earlier_ts_wins_over_rank() {
        let a = InputEvent::SessionClose {
            day: samples::day(),
            ts: Ts(1),
        };
        let b = InputEvent::SessionOpen {
            day: samples::day(),
            ts: Ts(2),
        };
        assert!(a.order_key() < b.order_key());
    }

    #[test]
    fn body_kind_matches_tag() {
        for ev in samples::output_events() {
            let v = serde_json::to_value(&ev.body).unwrap();
            assert_eq!(v["type"], ev.body.kind());
        }
    }
}
