//! Synthetic market configuration (docs/05 §9, §12).

use crate::ids::SymbolId;
use crate::inference::{PatternKind, RegimeState};
use crate::time::TradingDay;
use serde::{Deserialize, Serialize};

/// Version of the synthetic market's built-in tables; part of every run's config hash.
pub const MARKET_MODEL_VERSION: u32 = 2;

/// Synthetic market configuration (`config/market.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default, deny_unknown_fields)]
pub struct MarketConfig {
    /// Version (1).
    pub version: u32,
    /// Symbols including the benchmark (200).
    pub universe_size: u32,
    /// Warm-up sessions before the first trading session (80).
    pub warmup_days: u32,
    /// Sessions of benchmark history for the regime model (500).
    pub regime_history_days: u32,
    /// Sessions of minute history delivered at warm-up (22: the `rv_m` term of the volatility forecast).
    pub intraday_history_days: u32,
    /// Generate pre-market bars (true).
    pub premarket: bool,
    /// Multiplier on regime transition speed (1.0).
    pub regime_speed: f64,
    /// Regime of the first warm-up day; `None` draws from the stationary distribution.
    pub initial_regime: Option<RegimeState>,
    /// Catalyst items per symbol-session (0.015).
    pub catalyst_rate: f64,
    /// Generate halts (true).
    pub halts: bool,
    /// Scripted overlays (empty).
    pub scripts: Vec<Script>,
    /// Alternate-seed splice for the shifted-future test (`None`).
    pub future_splice: Option<FutureSplice>,
    /// Multiplier on every directional term of the generator (1.0; range 0–2; ADR 017): day-type
    /// drift profiles of the symbols and the market factor, the regime's factor drift, episode drift,
    /// the Range pull, the catalyst gap and the BlowOff and breakout gaps. Volatility, regime
    /// switching, volume, jumps, halts, spreads and correlation are untouched. 0 is the null market,
    /// on which every log-price is a martingale; 0.35 the `hard` market.
    pub drift_scale: f64,
}

/// `drift_scale` of the `hard` market preset.
pub const HARD_DRIFT_SCALE: f64 = 0.35;

/// A named market (ADR 017), usable wherever the `exercise` preset is: it sets
/// [`MarketConfig::drift_scale`] before any market override.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum MarketPreset {
    /// The defaults (`drift_scale = 1`).
    Standard,
    /// Weaker directional terms (`drift_scale = 0.35`).
    Hard,
    /// No directional term at all (`drift_scale = 0`): nothing should find an edge. Runs are
    /// labelled `null market: ` and results carry [`crate::eval::NULL_MARKET_NOTICE`].
    Null,
}

impl MarketPreset {
    /// The wire name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Hard => "hard",
            Self::Null => "null",
        }
    }

    /// Parses a wire name.
    pub fn parse(s: &str) -> Result<Self, crate::CoreError> {
        match s {
            "standard" => Ok(Self::Standard),
            "hard" => Ok(Self::Hard),
            "null" => Ok(Self::Null),
            _ => Err(crate::CoreError::InvalidConfig(format!(
                "unknown market preset {s} (known: standard, hard, null)"
            ))),
        }
    }

    /// The preset's `drift_scale` (1, 0.35 or 0).
    pub fn drift_scale(self) -> f64 {
        match self {
            Self::Standard => 1.0,
            Self::Hard => HARD_DRIFT_SCALE,
            Self::Null => 0.0,
        }
    }

    /// Applies the preset to the market section, and nothing else.
    pub fn apply(self, market: &mut MarketConfig) {
        market.drift_scale = self.drift_scale();
    }
}

/// The run label on a market with `drift_scale`: `null market: <label>` on the null market
/// (`drift_scale == 0`), the label unchanged otherwise.
pub fn market_label(drift_scale: f64, label: Option<String>) -> Option<String> {
    if drift_scale == 0.0 {
        Some(
            format!("null market: {}", label.as_deref().unwrap_or(""))
                .trim_end()
                .to_owned(),
        )
    } else {
        label
    }
}

impl Default for MarketConfig {
    fn default() -> Self {
        Self {
            version: 1,
            universe_size: 200,
            warmup_days: 80,
            regime_history_days: 500,
            intraday_history_days: 22,
            premarket: true,
            regime_speed: 1.0,
            initial_regime: None,
            catalyst_rate: 0.015,
            halts: true,
            scripts: Vec::new(),
            future_splice: None,
            drift_scale: 1.0,
        }
    }
}

/// From `(day, minute)` on, every draw comes from `seed` (docs/05 §9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct FutureSplice {
    /// Trading day of the splice.
    pub day: TradingDay,
    /// Minute of session from which the alternate path applies.
    pub minute: u16,
    /// Alternate seed.
    pub seed: u64,
}

/// A fixed overlay on the stochastic market (docs/05 §9).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Script {
    /// Regime sequence 15 Bull, 10 Chop, 10 Bear, 5 Stress, repeating.
    RegimeTour,
    /// Symbols 1–5 take the five day types every session.
    DayTypeGallery,
    /// One symbol-day fixed.
    Force {
        /// Symbol.
        symbol: SymbolId,
        /// Sessions after the first trading session.
        day_offset: u32,
        /// Forced episode.
        episode: Option<PatternKind>,
        /// Forced day type.
        day_type: Option<PatternKind>,
    },
    /// The classic pump-pattern sequence on a nano cap.
    PumpClassic {
        /// Symbol.
        symbol: SymbolId,
    },
    /// Drop, duplicate or reorder bars and emit invalid bars at the provider boundary.
    DataFaults {
        /// Fault rate per bar.
        rate: f64,
    },
    /// Market gap of −4σ with the regime forced to Stress.
    StressGap {
        /// Sessions after the first trading session.
        day_offset: u32,
    },
}
