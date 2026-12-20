//! Plan types: `TradePlan`, entries, targets, abstentions (docs/03 §6).

use crate::ids::{PlanId, SymbolId};
use crate::inference::{OutcomeEstimate, PatternKind};
use crate::screener::Evidence;
use crate::time::{BucketId, Ts};
use serde::{Deserialize, Serialize};

/// Direction of a plan; the Phase 1 policy rejects `Short`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// Buy first.
    Long,
    /// Sell first.
    Short,
}

/// A strategy and its version.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct StrategyRef {
    /// Strategy id.
    pub id: String,
    /// Strategy version.
    pub version: u32,
}

/// How a plan enters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EntrySpec {
    /// At market on the next bar.
    Market,
    /// Limit at `px`.
    Limit {
        /// Limit price.
        px: f64,
    },
    /// Buy when price trades at or above `trigger`; `limit` caps the fill.
    StopLimit {
        /// Trigger price.
        trigger: f64,
        /// Limit price.
        limit: f64,
    },
}

/// A profit target: price and fraction of the position (fractions sum to 1).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Target {
    /// Target price.
    pub px: f64,
    /// Fraction of the position.
    pub frac: f64,
}

/// Life-cycle state of a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PlanStatus {
    /// Proposed by a strategy.
    Proposed,
    /// Sized by the allocator.
    Sized,
    /// Approved by the risk gate.
    Approved,
    /// Rejected by the allocator or risk gate.
    Rejected,
    /// Entry order working.
    Working,
    /// Position open.
    Open,
    /// Position closed.
    Closed,
    /// Entry not filled before expiry.
    Expired,
    /// Cancelled.
    Cancelled,
    /// A shadow plan: a well-formed setup kept only for calibration (never ranked, sized, gated or ordered).
    Shadow,
    /// A shadow plan replaced, before it entered, by a real plan of the same strategy and symbol; not resolved.
    Superseded,
}

/// A conditional trade plan proposed by a strategy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TradePlan {
    /// Plan id.
    pub id: PlanId,
    /// Symbol.
    pub symbol: SymbolId,
    /// Creation time.
    pub created: Ts,
    /// Proposing strategy.
    pub strategy: StrategyRef,
    /// Capital bucket.
    pub bucket: BucketId,
    /// Direction.
    pub side: Side,
    /// Pattern the plan relies on.
    pub thesis: PatternKind,
    /// Entry.
    pub entry: EntrySpec,
    /// Price the plan was built from (last completed close).
    pub ref_px: f64,
    /// Stop price.
    pub stop_px: f64,
    /// At least one target; ascending for longs.
    pub targets: Vec<Target>,
    /// Entry not filled by then → `Expired`.
    pub expiry: Ts,
    /// Position still open then → exit at market.
    pub time_stop: Ts,
    /// Planned entry price − stop, > 0.
    pub r_per_share: f64,
    /// Spread, impact and fees, round trip, per share.
    pub est_cost_per_share: f64,
    /// Outcome estimate.
    pub outcome: OutcomeEstimate,
    /// Stable invalidation codes, e.g. `"close_below_vwap_2bars"`.
    pub invalidation: Vec<String>,
    /// Evidence.
    pub evidence: Vec<Evidence>,
    /// Current status.
    pub status: PlanStatus,
    /// Why this is a shadow plan (the abstention code it was made from); `None` for a real plan.
    #[serde(default)]
    pub shadow_reason: Option<AbstainCode>,
}

/// Why a strategy (or inference) did not propose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum AbstainCode {
    /// Not enough history.
    NotWarm,
    /// Stale data.
    StaleData,
    /// Model confidence too low.
    LowConfidence,
    /// Symbol halted.
    Halted,
    /// No setup present.
    NoSetup,
    /// Expected result negative.
    NegativeEdge,
    /// Outside the strategy's buckets.
    OutsideBucket,
    /// Regime not allowed.
    RegimeBlocked,
    /// Costs exceed the expected edge.
    CostsExceedEdge,
    /// A burn-in session: the setup only teaches calibration (kept as a shadow plan).
    BurnIn,
}

/// A recorded decision not to propose.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Abstention {
    /// Symbol.
    pub symbol: SymbolId,
    /// Time of the inputs used.
    pub as_of: Ts,
    /// Strategy.
    pub strategy: StrategyRef,
    /// Reason.
    pub code: AbstainCode,
    /// Details.
    pub detail: Vec<Evidence>,
    /// The shadow plan made from this abstention, if any.
    #[serde(default)]
    pub plan: Option<PlanId>,
}
