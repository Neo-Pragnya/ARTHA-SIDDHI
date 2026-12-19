//! Screener types: `Evidence`, `ScreenerCandidate`, `PumpRisk`, `RejectCode`, `Tag` (docs/03 §5, docs/06 §6).

use crate::ids::SymbolId;
use crate::time::Ts;
use serde::{Deserialize, Serialize};

/// One named input to a score or decision, with its raw and normalised value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Evidence {
    /// Stable dotted name, e.g. `"intraday.rvol_tod"`.
    pub key: String,
    /// Raw value.
    pub value: Option<f64>,
    /// Value mapped to 0..1 (or -1..1 when signed) by the consumer's rule.
    pub norm: Option<f64>,
    /// Contribution weight in the consumer's score; 0 when informational.
    pub weight: f64,
    /// True when the input was missing (and dropped out of the score).
    pub missing: bool,
    /// Optional human-readable note.
    pub note: Option<String>,
}

impl Evidence {
    /// Evidence with a present value; `norm` and `weight` as given, no note.
    pub fn new(key: impl Into<String>, value: Option<f64>, norm: Option<f64>, weight: f64) -> Self {
        let value = crate::num::finite_opt(value);
        Self {
            key: key.into(),
            missing: value.is_none(),
            value,
            norm: crate::num::finite_opt(norm),
            weight,
            note: None,
        }
    }

    /// Informational evidence (weight 0).
    pub fn info(key: impl Into<String>, value: Option<f64>) -> Self {
        Self::new(key, value, None, 0.0)
    }

    /// Adds a note.
    #[must_use]
    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }
}

/// Why a symbol is not eligible, in the evaluation order of docs/06 §6.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum RejectCode {
    /// Last price below the minimum.
    PriceBelowMin,
    /// Last price above the maximum.
    PriceAboveMax,
    /// Average dollar volume too low.
    DollarVolumeLow,
    /// ATR % below the minimum.
    AtrPctLow,
    /// ATR % above the maximum.
    AtrPctHigh,
    /// Spread too wide.
    SpreadWide,
    /// Not enough history.
    NotWarm,
    /// Stale data.
    StaleData,
    /// Halted.
    Halted,
    /// Pump-pattern risk at or above the block level.
    PumpRisk,
    /// The benchmark is never a candidate.
    Benchmark,
    /// Excluded by configuration.
    Excluded,
}

/// Descriptive label attached to a candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Tag {
    /// Gap up of at least 1.5 daily sigmas.
    GapUp,
    /// Gap down of at least 1.5 daily sigmas.
    GapDown,
    /// Time-of-day relative volume ≥ 2.
    HighRvol,
    /// Bollinger inside Keltner.
    Squeeze,
    /// Efficient, directional day.
    TrendDay,
    /// Within 2% of the 20-session high.
    NearHigh,
    /// Credible catalyst in the last session.
    Catalyst,
    /// Spread above half the limit.
    Illiquid,
    /// Pump-pattern risk score ≥ 40.
    PumpRisk,
}

/// Pump-pattern risk estimate (never an accusation).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PumpRisk {
    /// Score 0..100.
    pub score: f64,
    /// Confidence 0..1 (0.5 in Phase 1).
    pub confidence: f64,
    /// Inputs behind the score.
    pub evidence: Vec<Evidence>,
}

/// One symbol's screener result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ScreenerCandidate {
    /// Symbol.
    pub symbol: SymbolId,
    /// Time of the features used.
    pub as_of: Ts,
    /// True when every eligibility rule passed.
    pub eligible: bool,
    /// Failed rules; empty when eligible.
    pub rejections: Vec<RejectCode>,
    /// Score 0..100, higher ranks first.
    pub score: f64,
    /// 1-based rank among eligible symbols; `None` when not eligible.
    pub rank: Option<u32>,
    /// Labels.
    pub tags: Vec<Tag>,
    /// Score components.
    pub components: Vec<Evidence>,
    /// Pump-pattern risk, when computed.
    pub pump_risk: Option<PumpRisk>,
}
