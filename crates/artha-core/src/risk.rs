//! Allocation and risk types: `AllocationDecision`, `RiskCode`, `RiskCheck`, `RiskDecision` (docs/03 §6).

use crate::ids::{DecisionId, PlanId, SymbolId};
use crate::money::Money;
use crate::time::Ts;
use serde::{Deserialize, Serialize};

/// The bound that set a plan's quantity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum SizingBound {
    /// Risk budget.
    Risk,
    /// Available cash.
    Cash,
    /// Per-position cap.
    PositionCap,
    /// Liquidity (participation) cap.
    Liquidity,
    /// Bucket envelope.
    Bucket,
    /// Kelly scaling.
    Kelly,
    /// No position slot left (`max_open_positions`).
    Slots,
    /// Below the minimum notional (`min_notional`).
    MinNotional,
    /// No positive loss per share (or no reference price): nothing can be sized.
    Zero,
}

/// The allocator's sizing of one plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AllocationDecision {
    /// Plan.
    pub plan: PlanId,
    /// Decision time.
    pub as_of: Ts,
    /// Rank among proposals in this scan.
    pub rank: u32,
    /// Utility used for ranking.
    pub utility: f64,
    /// Shares; 0 = not funded.
    pub qty: i64,
    /// Notional of `qty`.
    pub notional: Money,
    /// `qty × (r_per_share + est_cost_per_share)`.
    pub risk: Money,
    /// The bound that set `qty`.
    pub binding: SizingBound,
    /// Quantity allowed by the risk budget.
    pub qty_by_risk: i64,
    /// Quantity allowed by cash.
    pub qty_by_cash: i64,
    /// Quantity allowed by the position cap.
    pub qty_by_position_cap: i64,
    /// Quantity allowed by liquidity.
    pub qty_by_liquidity: i64,
    /// Quantity allowed by the bucket.
    pub qty_by_bucket: i64,
    /// Kelly scale applied.
    pub kelly_scale: f64,
}

/// A risk check; the declaration order is the fixed order in which checks run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum RiskCode {
    /// Environment refused (Live).
    EnvironmentRefused,
    /// Kill switch engaged.
    KillSwitch,
    /// Daily loss limit reached.
    DailyLossLimit,
    /// Drawdown limit reached.
    DrawdownLimit,
    /// Stale quote or feature.
    StaleData,
    /// Symbol halted.
    Halted,
    /// Outside the trading session.
    OutsideSession,
    /// Bucket closed.
    BucketClosed,
    /// Side not allowed by policy.
    SideNotAllowed,
    /// Price below the minimum.
    PriceBelowMin,
    /// Pump-pattern risk.
    PumpRisk,
    /// Event restriction (e.g. earnings).
    EventRestricted,
    /// Zero quantity.
    ZeroQuantity,
    /// Stop on the wrong side or missing.
    InvalidStop,
    /// Not enough cash.
    InsufficientCash,
    /// Bucket envelope exceeded.
    BucketEnvelope,
    /// Position cap exceeded.
    PositionCap,
    /// Symbol concentration exceeded.
    SymbolConcentration,
    /// Sector cap exceeded.
    SectorCap,
    /// Gross exposure exceeded.
    GrossExposure,
    /// Too many open positions.
    MaxOpenPositions,
    /// Open risk exceeded.
    OpenRisk,
    /// Liquidity cap exceeded.
    LiquidityCap,
    /// Spread too wide.
    SpreadWide,
    /// Order rate exceeded.
    OrderRate,
    /// Duplicate idempotency key.
    DuplicateIntent,
    /// Overnight holding not allowed.
    OvernightNotAllowed,
}

impl RiskCode {
    /// Every code in the fixed check order.
    pub const ALL: [RiskCode; 27] = [
        RiskCode::EnvironmentRefused,
        RiskCode::KillSwitch,
        RiskCode::DailyLossLimit,
        RiskCode::DrawdownLimit,
        RiskCode::StaleData,
        RiskCode::Halted,
        RiskCode::OutsideSession,
        RiskCode::BucketClosed,
        RiskCode::SideNotAllowed,
        RiskCode::PriceBelowMin,
        RiskCode::PumpRisk,
        RiskCode::EventRestricted,
        RiskCode::ZeroQuantity,
        RiskCode::InvalidStop,
        RiskCode::InsufficientCash,
        RiskCode::BucketEnvelope,
        RiskCode::PositionCap,
        RiskCode::SymbolConcentration,
        RiskCode::SectorCap,
        RiskCode::GrossExposure,
        RiskCode::MaxOpenPositions,
        RiskCode::OpenRisk,
        RiskCode::LiquidityCap,
        RiskCode::SpreadWide,
        RiskCode::OrderRate,
        RiskCode::DuplicateIntent,
        RiskCode::OvernightNotAllowed,
    ];
}

/// The result of one check.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RiskCheck {
    /// Check.
    pub code: RiskCode,
    /// True when it passed.
    pub passed: bool,
    /// Observed value.
    pub value: f64,
    /// Limit compared against.
    pub limit: f64,
    /// Evidence of a `ZeroQuantity` check on a plan: the sizing bound that reached zero (its allocation's
    /// `binding`); `None` on every other check.
    #[serde(default)]
    pub binding: Option<SizingBound>,
}

/// What a risk decision is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RiskSubject {
    /// A sized plan.
    Plan {
        /// Plan.
        plan: PlanId,
    },
    /// A manual order.
    Manual {
        /// Symbol.
        symbol: SymbolId,
    },
    /// An exit.
    Exit {
        /// Symbol.
        symbol: SymbolId,
    },
}

/// The risk gate's verdict.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RiskDecision {
    /// Decision id.
    pub id: DecisionId,
    /// Subject.
    pub subject: RiskSubject,
    /// Decision time.
    pub as_of: Ts,
    /// True when every check passed.
    pub approved: bool,
    /// Every check that ran, in `RiskCode` order; failed ones are the rejection reasons.
    pub checks: Vec<RiskCheck>,
    /// Policy version.
    pub policy_version: u32,
    /// The manual order's `client_ref` (docs/04 §7); `None` for plans, exits by rule and closes.
    #[serde(default)]
    pub client_ref: Option<String>,
}

impl RiskDecision {
    /// Codes of the failed checks, in check order.
    pub fn failed(&self) -> Vec<RiskCode> {
        self.checks.iter().filter(|c| !c.passed).map(|c| c.code).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_is_in_declaration_order() {
        let mut sorted = RiskCode::ALL;
        sorted.sort();
        assert_eq!(sorted, RiskCode::ALL);
    }
}
