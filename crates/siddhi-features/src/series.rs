//! Indicator series for the chart API (`GET …/indicators?tf=&set=`, docs/04 §4).

use crate::indicator::Indicator;
use crate::ma::Ema;
use crate::osc::Rsi;
use crate::range::{Atr, Bollinger};
use crate::session::SessionVwap;
use artha_core::CoreError;
use artha_core::market::Bar;
use artha_core::time::{HOUR_MS, Timeframe, Ts};
use serde::Serialize;

/// Which indicator groups to compute: `vwap`, `ema`, `bands`, `atr`, `rsi`, `volume`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct IndicatorSet {
    /// Session VWAP (intraday timeframes only).
    pub vwap: bool,
    /// EMA(9) and EMA(20) of close.
    pub ema: bool,
    /// Bollinger(20, 2) mid, upper and lower.
    pub bands: bool,
    /// ATR(14).
    pub atr: bool,
    /// RSI(14).
    pub rsi: bool,
    /// Volume.
    pub volume: bool,
}

impl IndicatorSet {
    /// Every group.
    pub const ALL: IndicatorSet = IndicatorSet {
        vwap: true,
        ema: true,
        bands: true,
        atr: true,
        rsi: true,
        volume: true,
    };

    /// Parses a comma-separated list such as `"vwap,ema,bands"`; empty means none.
    pub fn parse(s: &str) -> Result<Self, CoreError> {
        let mut set = Self::default();
        for name in s.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            match name {
                "vwap" => set.vwap = true,
                "ema" => set.ema = true,
                "bands" => set.bands = true,
                "atr" => set.atr = true,
                "rsi" => set.rsi = true,
                "volume" => set.volume = true,
                other => {
                    return Err(CoreError::InvalidInput(format!(
                        "unknown indicator set {other:?}"
                    )));
                }
            }
        }
        Ok(set)
    }
}

/// One named series aligned to the bars.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NamedSeries {
    /// Series name (`vwap`, `ema9`, `ema20`, `bb_mid`, `bb_upper`, `bb_lower`, `atr`, `rsi`, `volume`).
    pub name: &'static str,
    /// One value per bar; `None` while warming up.
    pub values: Vec<Option<f64>>,
}

/// Indicator values aligned to a bar slice: `ts[i]` is the open time of bar `i`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct IndicatorSeries {
    /// Bar open times.
    pub ts: Vec<Ts>,
    /// Series in a fixed order.
    pub series: Vec<NamedSeries>,
}

impl IndicatorSeries {
    /// Folds fresh indicators over `bars` (oldest first). VWAP resets at each new session (a gap of
    /// at least 6 hours between bars) and is omitted for `D1`.
    pub fn compute(bars: &[Bar], tf: Timeframe, set: IndicatorSet) -> Self {
        let mut series = Vec::new();
        let mut push =
            |name: &'static str, values: Vec<Option<f64>>| series.push(NamedSeries { name, values });
        if set.vwap && tf != Timeframe::D1 {
            let mut v = SessionVwap::new();
            let mut prev: Option<Ts> = None;
            let vals = bars
                .iter()
                .map(|b| {
                    if prev.is_some_and(|p| b.ts.ms_since(p) >= 6 * HOUR_MS) {
                        v.reset();
                    }
                    prev = Some(b.ts);
                    v.update(b)
                })
                .collect();
            push("vwap", vals);
        }
        if set.ema {
            let mut e9 = Ema::new(9);
            let mut e20 = Ema::new(20);
            push("ema9", bars.iter().map(|b| e9.update(&b.c)).collect());
            push("ema20", bars.iter().map(|b| e20.update(&b.c)).collect());
        }
        if set.bands {
            let mut bb = Bollinger::new(20, 2.0);
            let out: Vec<_> = bars.iter().map(|b| bb.update(&b.c)).collect();
            push("bb_mid", out.iter().map(|o| o.map(|x| x.mid)).collect());
            push("bb_upper", out.iter().map(|o| o.map(|x| x.upper)).collect());
            push("bb_lower", out.iter().map(|o| o.map(|x| x.lower)).collect());
        }
        if set.atr {
            let mut a = Atr::new(14);
            push("atr", bars.iter().map(|b| a.update(b)).collect());
        }
        if set.rsi {
            let mut r = Rsi::new(14);
            push("rsi", bars.iter().map(|b| r.update(&b.c)).collect());
        }
        if set.volume {
            push("volume", bars.iter().map(|b| Some(b.v)).collect());
        }
        Self {
            ts: bars.iter().map(|b| b.ts).collect(),
            series,
        }
    }
}
