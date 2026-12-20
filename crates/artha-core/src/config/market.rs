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
    /// One symbol-day follows a scripted price line (WP-46): the latent regular-session price is the
    /// piecewise-linear line through `waypoints` (minute of session 0–390, price in dollars), plus
    /// `noise` times the symbol's own simulated increments. The close of regular minute `r` is the
    /// line at minute `r + 1`, rounded to the tick, when `noise = 0`.
    Path {
        /// Symbol.
        symbol: SymbolId,
        /// Sessions after the first trading session (burn-in and warm-up sessions are negative and
        /// cannot be scripted).
        day_offset: u32,
        /// `(minute of session, price)` points, minutes strictly increasing, prices positive.
        #[cfg_attr(feature = "openapi", schema(value_type = Vec<Vec<f64>>))]
        waypoints: Vec<(u16, f64)>,
        /// Share of the symbol's simulated wiggle kept around the line (0–1; 0 = the line itself).
        #[serde(default)]
        noise: f64,
        /// Optional `(minute, multiplier)` points of a piecewise-linear volume multiplier.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "openapi", schema(value_type = Vec<Vec<f64>>))]
        volume_mult: Vec<(u16, f64)>,
        /// True (default): the first waypoint is an absolute price, and its distance from the
        /// previous close is the opening gap. False: every waypoint price is scaled by
        /// `previous close / first waypoint price`, so the line starts at the previous close.
        #[serde(default = "default_true", skip_serializing_if = "is_true")]
        open_gap: bool,
    },
    /// One symbol is halted for `minutes` minutes from the close of regular minute `minute`
    /// (WP-46): a `HaltChange` pair, flat bars without quotes, then a reopening bar at the latent price.
    Halt {
        /// Symbol.
        symbol: SymbolId,
        /// Sessions after the first trading session.
        day_offset: u32,
        /// Regular minute (0 = 09:30) whose close starts the halt.
        minute: u16,
        /// Halt length in minutes (at least 1).
        minutes: u16,
    },
    /// One symbol-day's quoted spread parameter is `bps` instead of its own (WP-46).
    Spread {
        /// Symbol.
        symbol: SymbolId,
        /// Sessions after the first trading session.
        day_offset: u32,
        /// Base spread in basis points (the quote rule of docs/05 §7 widens it at the open).
        bps: f64,
    },
    /// One symbol-day's volume is multiplied by `mult` (WP-46).
    Volume {
        /// Symbol.
        symbol: SymbolId,
        /// Sessions after the first trading session.
        day_offset: u32,
        /// Multiplier (positive).
        mult: f64,
    },
    /// No bars or quotes are delivered for one symbol for `minutes` minutes from regular minute
    /// `from_minute` (WP-46). The latent price keeps moving; the next delivered bar shows the move.
    Stale {
        /// Symbol.
        symbol: SymbolId,
        /// Sessions after the first trading session.
        day_offset: u32,
        /// First regular minute (0 = 09:30) without a bar.
        from_minute: u16,
        /// Minutes without a bar.
        minutes: u16,
    },
}

fn default_true() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_true(b: &bool) -> bool {
    *b
}
