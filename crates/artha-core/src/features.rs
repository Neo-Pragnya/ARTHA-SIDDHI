//! Feature types: `FeatureSet`, `IntradayFeatures`, `DailyFeatures`, `DataQuality` (docs/03 §4, docs/06 §3–4).
//!
//! `None` means "not available" (warming up, undefined, missing input); consumers never read it as zero.

use crate::ids::SymbolId;
use crate::time::Ts;
use serde::{Deserialize, Serialize};

/// Version of the feature field set; bumps on any field change.
pub const FEATURE_SCHEMA: u32 = 1;

/// All features of one symbol at one instant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FeatureSet {
    /// Symbol.
    pub symbol: SymbolId,
    /// Close time of the last completed bar used.
    pub as_of: Ts,
    /// `FEATURE_SCHEMA` at the time of computation.
    pub schema: u32,
    /// Intraday features (regular session).
    pub intraday: IntradayFeatures,
    /// Daily features from completed sessions only.
    pub daily: DailyFeatures,
    /// Data quality flags.
    pub quality: DataQuality,
}

impl FeatureSet {
    /// An empty feature set (every feature `None`) for `symbol` at `as_of`.
    pub fn empty(symbol: SymbolId, as_of: Ts) -> Self {
        Self {
            symbol,
            as_of,
            schema: FEATURE_SCHEMA,
            intraday: IntradayFeatures::default(),
            daily: DailyFeatures::default(),
            quality: DataQuality::default(),
        }
    }
}

/// Data quality of a symbol's features.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DataQuality {
    /// Features are stale (missing or faulty recent bars).
    pub stale: bool,
    /// One-minute bars missing or rejected today.
    pub bars_missing_today: u16,
    /// Enough history (`sessions ≥ 60` and 10 sessions of minute history).
    pub warm: bool,
    /// The symbol is halted.
    pub halted: bool,
    /// Open time of the last bar received.
    pub last_bar: Ts,
}

/// Intraday features, updated at each one-minute close of the regular session (docs/06 §3).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct IntradayFeatures {
    /// Last completed close.
    pub last: Option<f64>,
    /// Regular-session open.
    pub session_open: Option<f64>,
    /// Previous regular close.
    pub prev_close: Option<f64>,
    /// `session_open / prev_close − 1`.
    pub gap_pct: Option<f64>,
    /// `ln(last / session_open)`.
    pub ret_open: Option<f64>,
    /// Log return over the last 5 minutes.
    pub ret_5m: Option<f64>,
    /// Log return over the last 15 minutes.
    pub ret_15m: Option<f64>,
    /// Log return over the last 30 minutes.
    pub ret_30m: Option<f64>,
    /// Regular-session high so far.
    pub day_high: Option<f64>,
    /// Regular-session low so far.
    pub day_low: Option<f64>,
    /// `(last − day_low) / (day_high − day_low)`; `None` when the range is zero.
    pub range_pos: Option<f64>,
    /// Minutes since the high of day was set.
    pub hod_age_min: Option<f64>,
    /// Minutes since the low of day was set.
    pub lod_age_min: Option<f64>,
    /// Pre-market high.
    pub premkt_high: Option<f64>,
    /// Pre-market low.
    pub premkt_low: Option<f64>,
    /// Pre-market volume, shares.
    pub premkt_volume: Option<f64>,
    /// Opening-range high, available after its window.
    pub or_high: Option<f64>,
    /// Opening-range low, available after its window.
    pub or_low: Option<f64>,
    /// `+1` closed above `or_high`, `−1` below `or_low`, `0` inside.
    pub or_break: Option<f64>,
    /// Session VWAP.
    pub vwap: Option<f64>,
    /// `(last − vwap) / atr_5m`.
    pub vwap_dist_atr: Option<f64>,
    /// Change of VWAP over 15 minutes, basis points per minute.
    pub vwap_slope: Option<f64>,
    /// Fraction of session minutes that closed above VWAP.
    pub above_vwap_frac: Option<f64>,
    /// Number of times the close crossed VWAP today.
    pub vwap_cross_count: Option<f64>,
    /// ATR(14) on 5-minute bars, dollars.
    pub atr_5m: Option<f64>,
    /// Annualised realised volatility of today's one-minute returns so far (intraday).
    pub rv_intraday: Option<f64>,
    /// Today's realised variance so far ÷ forecast variance for the elapsed part of the session.
    pub rv_pace: Option<f64>,
    /// Time-of-day relative volume.
    pub rvol_tod: Option<f64>,
    /// `Σ vwapᵢ·vᵢ` today, dollars.
    pub dollar_volume: Option<f64>,
    /// EMA(9) of 5-minute closes.
    pub ema9_5m: Option<f64>,
    /// EMA(20) of 5-minute closes.
    pub ema20_5m: Option<f64>,
    /// `(ema9_5m − ema20_5m) / atr_5m`.
    pub ema_trend: Option<f64>,
    /// RSI(14) on 5-minute bars.
    pub rsi_5m: Option<f64>,
    /// ADX(14) on 5-minute bars.
    pub adx_5m: Option<f64>,
    /// MACD histogram on 5-minute bars.
    pub macd_hist_5m: Option<f64>,
    /// Kaufman efficiency ratio on one-minute closes, 30 bars.
    pub efficiency_30m: Option<f64>,
    /// Count of consecutive confirmed higher pivot lows today.
    pub higher_lows: Option<f64>,
    /// Count of consecutive confirmed lower pivot highs today.
    pub lower_highs: Option<f64>,
    /// Most recent confirmed pivot high.
    pub last_pivot_high: Option<f64>,
    /// Most recent confirmed pivot low.
    pub last_pivot_low: Option<f64>,
    /// `(day_high − last) / (day_high − session_open)` when up; mirrored when down.
    pub pullback_depth: Option<f64>,
    /// Highest high of the last 30 completed minutes.
    pub high_30m: Option<f64>,
    /// Lowest low of the last 30 completed minutes.
    pub low_30m: Option<f64>,
    /// `(high_30m − low_30m)` ÷ `atr_5m`.
    pub range_30m_atr: Option<f64>,
    /// `(ask − bid) / mid × 1e4` from the latest quote.
    pub spread_bps: Option<f64>,
    /// Minutes since the regular open.
    pub minute_of_session: Option<u16>,
    /// Fraction of the regular session elapsed.
    pub frac_session: Option<f64>,
}

/// Daily features computed at session close from completed sessions (docs/06 §4).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DailyFeatures {
    /// Last completed close.
    pub close: Option<f64>,
    /// The completed close before `close`.
    pub prev_close: Option<f64>,
    /// One-session log return.
    pub ret_1d: Option<f64>,
    /// Five-session log return.
    pub ret_5d: Option<f64>,
    /// Twenty-session log return.
    pub ret_20d: Option<f64>,
    /// Daily ATR(14), dollars.
    pub atr14: Option<f64>,
    /// ATR ÷ close.
    pub atr_pct: Option<f64>,
    /// Close-to-close volatility, 20 sessions, annualised.
    pub hv20_cc: Option<f64>,
    /// Yang–Zhang volatility, 20 sessions, annualised.
    pub hv20_yz: Option<f64>,
    /// Annualised √EWMA variance.
    pub ewma_vol: Option<f64>,
    /// Realised variance of the last session.
    pub rv_d1: Option<f64>,
    /// Mean realised variance over 5 sessions.
    pub rv_w: Option<f64>,
    /// Mean realised variance over 22 sessions.
    pub rv_m: Option<f64>,
    /// SMA(20) of close.
    pub sma20: Option<f64>,
    /// SMA(50) of close.
    pub sma50: Option<f64>,
    /// EMA(20) of close.
    pub ema20: Option<f64>,
    /// Five-session change of SMA20 ÷ ATR.
    pub sma20_slope: Option<f64>,
    /// Daily ADX(14).
    pub adx14: Option<f64>,
    /// Daily RSI(14).
    pub rsi14: Option<f64>,
    /// Bollinger %B.
    pub bb_pctb: Option<f64>,
    /// Bollinger bandwidth.
    pub bb_width: Option<f64>,
    /// Percentile of bandwidth over 120 sessions.
    pub bb_width_pctile: Option<f64>,
    /// Bollinger inside Keltner.
    pub squeeze_on: Option<bool>,
    /// Length of the current squeeze, sessions.
    pub squeeze_days: Option<f64>,
    /// 20-session highest high.
    pub donchian_high20: Option<f64>,
    /// 20-session lowest low.
    pub donchian_low20: Option<f64>,
    /// `close / donchian_high20 − 1`.
    pub dist_high20: Option<f64>,
    /// Narrowest range of seven sessions.
    pub nr7: Option<bool>,
    /// `(max high − min low) / close` over 10 sessions.
    pub range10_pct: Option<f64>,
    /// Consecutive up closes.
    pub up_streak: Option<f64>,
    /// Consecutive down closes.
    pub down_streak: Option<f64>,
    /// Mean daily volume, 20 sessions, shares.
    pub adv20: Option<f64>,
    /// Mean daily dollar volume, 20 sessions.
    pub dollar_adv20: Option<f64>,
    /// `ret_20d − benchmark ret_20d`.
    pub rs20: Option<f64>,
    /// Slope of daily returns on benchmark returns, 60 sessions.
    pub beta60: Option<f64>,
    /// Last return against the previous 60 sessions' standard deviation.
    pub ret_z: Option<f64>,
    /// Five-session volume ÷ float.
    pub float_rotation_5d: Option<f64>,
    /// Completed sessions available.
    pub sessions: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_features_serialise_missing_as_null() {
        let fs = FeatureSet::empty(SymbolId(1), Ts(60_000));
        let v = serde_json::to_value(&fs).unwrap();
        assert!(v["intraday"]["last"].is_null());
        assert!(v["daily"]["nr7"].is_null());
        assert_eq!(v["daily"]["sessions"], 0);
        assert_eq!(v["schema"], FEATURE_SCHEMA);
        let back: FeatureSet = serde_json::from_value(v).unwrap();
        assert_eq!(back, fs);
    }

    #[test]
    fn field_counts_match_docs() {
        let v = serde_json::to_value(IntradayFeatures::default()).unwrap();
        assert_eq!(v.as_object().unwrap().len(), 47);
        let v = serde_json::to_value(DailyFeatures::default()).unwrap();
        assert_eq!(v.as_object().unwrap().len(), 38);
    }
}
