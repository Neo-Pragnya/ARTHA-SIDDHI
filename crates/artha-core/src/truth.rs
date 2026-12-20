//! Truth labels of the synthetic market (docs/05 §10). Truth never enters the kernel; only
//! `artha-market`, `artha-eval`, `artha-store` and `artha-api` use these types.

use crate::ids::SymbolId;
use crate::inference::{PatternKind, RegimeState};
use crate::time::TradingDay;
use serde::{Deserialize, Serialize};

/// The hidden labels of one symbol on one day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TruthSymbolDay {
    /// Symbol.
    pub symbol: SymbolId,
    /// Day.
    pub day: TradingDay,
    /// Multi-day episode.
    pub episode: PatternKind,
    /// Day index within the episode (from 0).
    pub episode_day: u16,
    /// Episode length in sessions.
    pub episode_len: u16,
    /// Intraday day type.
    pub day_type: PatternKind,
    /// Drift profile knots `(τ, m)`, serialised as two-element arrays.
    #[cfg_attr(feature = "openapi", schema(value_type = Vec<Vec<f64>>))]
    pub knots: Vec<(f64, f64)>,
    /// σ actually used (open-to-close, idiosyncratic).
    pub sigma_day: f64,
    /// Overnight gap applied before the session.
    pub gap: f64,
    /// Catalyst item id, if any.
    pub catalyst: Option<u64>,
    /// Minute of session of the realised high.
    pub hod_min: u16,
    /// Minute of session of the realised low.
    pub lod_min: u16,
    /// Halts during the day.
    pub halts: u8,
    /// True when a `path` script drew this symbol-day (WP-46): `day_type` is then the type that was
    /// drawn before the script replaced the price line, and says nothing about the bars. Omitted
    /// when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "openapi", schema(required = false))]
    pub scripted: bool,
}

/// The hidden labels of one session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TruthSession {
    /// Day.
    pub day: TradingDay,
    /// Market regime.
    pub regime: RegimeState,
    /// Day type of the market factor.
    pub factor_day_type: PatternKind,
    /// Per symbol.
    pub symbols: Vec<TruthSymbolDay>,
}
