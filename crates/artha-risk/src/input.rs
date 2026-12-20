//! What the gate is asked about (`GateInput`) and what it reads of the market (`MarketView`).

use artha_core::calendar::SessionBounds;
use artha_core::ids::SymbolId;
use artha_core::market::{CatalystItem, Quote, Universe};
use artha_core::order::{OrderKind, OrderSide};
use artha_core::plan::TradePlan;
use artha_core::risk::{AllocationDecision, RiskSubject};
use artha_core::run::Environment;
use artha_core::time::{BucketId, Session, TradingDay, Ts};

/// A console order that opens or adds to a position (all checks run).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ManualEntry {
    /// Symbol.
    pub symbol: SymbolId,
    /// Buy opens a long; Sell opens a short (refused unless shorting is enabled).
    pub side: OrderSide,
    /// Shares.
    pub qty: i64,
    /// Order kind; `E` is the limit, the stop or trigger, or the ask for a market order.
    pub kind: OrderKind,
    /// Protective stop, dollars; a manual buy without one fails `InvalidStop`.
    pub stop_px: Option<f64>,
    /// Bucket whose envelope it uses; `None` = the current bucket.
    pub bucket: Option<BucketId>,
}

/// An order that reduces a position: position management, a target or stop, flattening, the console.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitOrder {
    /// Symbol.
    pub symbol: SymbolId,
    /// Side (Sell for a long position).
    pub side: OrderSide,
    /// Shares.
    pub qty: i64,
}

/// The order a decision is about.
#[derive(Debug, Clone, Copy)]
pub enum GateSubject<'a> {
    /// A sized plan: its allocation gives the quantity.
    Plan {
        /// The plan.
        plan: &'a TradePlan,
        /// Its allocation decision.
        alloc: &'a AllocationDecision,
    },
    /// A manual entry.
    Manual(ManualEntry),
    /// An exit.
    Exit(ExitOrder),
}

/// One request to the gate.
#[derive(Debug, Clone, Copy)]
pub struct GateInput<'a> {
    /// Environment of the run (`Live` is refused).
    pub env: Environment,
    /// Idempotency key of the order that would be created (`"{run}:{plan or 'm'}:{role}:{n}"`).
    pub key: &'a str,
    /// What is asked about.
    pub subject: GateSubject<'a>,
}

impl GateInput<'_> {
    /// The contract form of the subject.
    pub fn risk_subject(&self) -> RiskSubject {
        match self.subject {
            GateSubject::Plan { plan, .. } => RiskSubject::Plan { plan: plan.id },
            GateSubject::Manual(m) => RiskSubject::Manual { symbol: m.symbol },
            GateSubject::Exit(x) => RiskSubject::Exit { symbol: x.symbol },
        }
    }

    /// The symbol the order is in.
    pub fn symbol(&self) -> SymbolId {
        match self.subject {
            GateSubject::Plan { plan, .. } => plan.symbol,
            GateSubject::Manual(m) => m.symbol,
            GateSubject::Exit(x) => x.symbol,
        }
    }
}

/// The market as the gate reads it at `now`, for the subject's symbol. Built by the engine from
/// data released at or before `now` only.
#[derive(Debug, Clone, Copy)]
pub struct MarketView<'a> {
    /// Decision time.
    pub now: Ts,
    /// Trading day of `now`.
    pub day: TradingDay,
    /// Session bounds of `day` (early closes included).
    pub bounds: SessionBounds,
    /// Session at `now`.
    pub session: Session,
    /// Current bucket (`Calendar::bucket_at`), if any.
    pub bucket: Option<BucketId>,
    /// Latest quote of the symbol.
    pub quote: Option<Quote>,
    /// Time of the symbol's latest feature update.
    pub features_ts: Option<Ts>,
    /// True while the symbol is halted.
    pub halted: bool,
    /// Pump-pattern risk score, 0–100 (`None` = no score; treated as 0).
    pub pump_score: Option<f64>,
    /// 20-session average daily volume, shares.
    pub adv20: f64,
    /// Catalyst items of the symbol; only those in `[catalysts_since, now]` count.
    pub catalysts: &'a [CatalystItem],
    /// Start of the look-back for restricted catalysts (the previous session's open).
    pub catalysts_since: Ts,
    /// The universe, for sector lookups.
    pub universe: &'a Universe,
}
