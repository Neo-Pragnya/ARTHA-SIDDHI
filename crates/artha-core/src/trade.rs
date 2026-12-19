//! Closed trades (docs/03 §7).

use crate::ids::{PlanId, SymbolId, TradeId};
use crate::inference::{PatternKind, RegimeState};
use crate::money::Money;
use crate::plan::StrategyRef;
use crate::time::{BucketId, Ts};
use serde::{Deserialize, Serialize};

/// Why a position was closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ExitReason {
    /// Target reached.
    Target,
    /// Stop hit.
    Stop,
    /// Time stop.
    TimeStop,
    /// End of the bucket.
    BucketEnd,
    /// End of the session.
    SessionEnd,
    /// Invalidation rule fired.
    Invalidated,
    /// Manual close.
    Manual,
    /// Kill switch.
    Kill,
}

/// A completed round trip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Trade {
    /// Trade id.
    pub id: TradeId,
    /// Plan, if any.
    pub plan: Option<PlanId>,
    /// Symbol.
    pub symbol: SymbolId,
    /// Strategy, if any.
    pub strategy: Option<StrategyRef>,
    /// Capital bucket.
    pub bucket: BucketId,
    /// Thesis, if any.
    pub thesis: Option<PatternKind>,
    /// Market regime at entry.
    pub regime: RegimeState,
    /// Entry time.
    pub entry_ts: Ts,
    /// Exit time.
    pub exit_ts: Ts,
    /// Shares.
    pub qty: i64,
    /// Quantity-weighted entry price.
    pub entry_px: f64,
    /// Quantity-weighted exit price.
    pub exit_px: f64,
    /// Gross result.
    pub gross: Money,
    /// Fees.
    pub fees: Money,
    /// Net result.
    pub net: Money,
    /// Net ÷ planned risk.
    pub r: f64,
    /// Adverse excursion in R.
    pub mae_r: f64,
    /// Favourable excursion in R.
    pub mfe_r: f64,
    /// Entry slippage, basis points.
    pub slip_entry_bps: f64,
    /// Exit slippage, basis points.
    pub slip_exit_bps: f64,
    /// Exit reason.
    pub exit_reason: ExitReason,
    /// The probability stated at entry.
    pub p_target: Option<f64>,
    /// True when the first target was reached.
    pub hit_target: bool,
    /// Holding time, minutes.
    pub hold_min: u32,
}

/// Shadow resolution of a proposed plan, funded or not (docs/10 §6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ShadowOutcome {
    /// The entry condition was never met before expiry.
    NotEntered,
    /// Entered; the first target was reached before the stop.
    Target,
    /// Entered; the stop was reached first.
    Stop,
    /// Entered; neither by the time stop.
    Timeout,
}

/// The shadow tracker's result for one plan (one share, no impact, no participation limit).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlanResolution {
    /// Plan.
    pub plan: PlanId,
    /// Resolution time.
    pub resolved: Ts,
    /// Outcome.
    pub outcome: ShadowOutcome,
    /// Result in R (0 when not entered).
    pub r: f64,
    /// Adverse excursion in R.
    pub mae_r: f64,
    /// Favourable excursion in R.
    pub mfe_r: f64,
    /// Entry time, if entered.
    pub entered: Option<Ts>,
}
