//! Oscillators and trend measures: `Rsi`, `Macd`, `Adx`, `EfficiencyRatio` (docs/06 §2).

use crate::indicator::Indicator;
use crate::ma::{Ema, Wilder};
use crate::ring::{Ring, Window};
use artha_core::market::Bar;

/// Wilder RSI of closes, 0–100. With no losses it is 100; with no movement at all it is 50.
#[derive(Debug, Clone)]
pub struct Rsi {
    prev: Option<f64>,
    gain: Wilder,
    loss: Wilder,
}

impl Rsi {
    /// RSI of period `n` (default 14).
    pub fn new(n: usize) -> Self {
        Self {
            prev: None,
            gain: Wilder::new(n),
            loss: Wilder::new(n),
        }
    }
}

impl Indicator for Rsi {
    type Input = f64;
    type Output = f64;
    fn update(&mut self, c: &f64) -> Option<f64> {
        let prev = self.prev.replace(*c)?;
        let d = c - prev;
        let g = self.gain.update(&d.max(0.0));
        let l = self.loss.update(&(-d).max(0.0));
        let (g, l) = (g?, l?);
        Some(if l == 0.0 {
            if g == 0.0 { 50.0 } else { 100.0 }
        } else {
            100.0 - 100.0 / (1.0 + g / l)
        })
    }
    fn warmup(&self) -> usize {
        self.gain.warmup() + 1
    }
    fn reset(&mut self) {
        self.prev = None;
        self.gain.reset();
        self.loss.reset();
    }
}

/// MACD output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MacdOut {
    /// `EMA(f) − EMA(s)` of close.
    pub macd: f64,
    /// EMA(g) of `macd`.
    pub signal: f64,
    /// `macd − signal`.
    pub hist: f64,
}

/// MACD: EMA difference, its signal line and the histogram.
#[derive(Debug, Clone)]
pub struct Macd {
    fast: Ema,
    slow: Ema,
    signal: Ema,
}

impl Default for Macd {
    fn default() -> Self {
        Self::new(12, 26, 9)
    }
}

impl Macd {
    /// MACD(`f`, `s`, `g`) (default 12, 26, 9).
    pub fn new(f: usize, s: usize, g: usize) -> Self {
        Self {
            fast: Ema::new(f),
            slow: Ema::new(s),
            signal: Ema::new(g),
        }
    }
}

impl Indicator for Macd {
    type Input = f64;
    type Output = MacdOut;
    fn update(&mut self, c: &f64) -> Option<MacdOut> {
        let f = self.fast.update(c);
        let s = self.slow.update(c);
        let macd = f? - s?;
        let signal = self.signal.update(&macd)?;
        Some(MacdOut {
            macd,
            signal,
            hist: macd - signal,
        })
    }
    fn warmup(&self) -> usize {
        self.fast.warmup().max(self.slow.warmup()) + self.signal.warmup() - 1
    }
    fn reset(&mut self) {
        self.fast.reset();
        self.slow.reset();
        self.signal.reset();
    }
}

/// ADX output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdxOut {
    /// Average directional index, 0–100.
    pub adx: f64,
    /// `+DI`, 0–100.
    pub plus_di: f64,
    /// `−DI`, 0–100.
    pub minus_di: f64,
}

/// Wilder ADX with `+DI` and `−DI`. A zero smoothed range gives `DI = 0`; `DX = 0` when both DIs are 0.
#[derive(Debug, Clone)]
pub struct Adx {
    prev: Option<Bar>,
    tr: Wilder,
    pdm: Wilder,
    mdm: Wilder,
    adx: Wilder,
}

impl Adx {
    /// ADX of period `n` (default 14); first value after `2n` bars.
    pub fn new(n: usize) -> Self {
        Self {
            prev: None,
            tr: Wilder::new(n),
            pdm: Wilder::new(n),
            mdm: Wilder::new(n),
            adx: Wilder::new(n),
        }
    }
}

impl Indicator for Adx {
    type Input = Bar;
    type Output = AdxOut;
    fn update(&mut self, b: &Bar) -> Option<AdxOut> {
        let p = self.prev.replace(*b)?;
        let tr = (b.h - b.l).max((b.h - p.c).abs()).max((b.l - p.c).abs());
        let up = b.h - p.h;
        let down = p.l - b.l;
        let pdm = if up > down && up > 0.0 { up } else { 0.0 };
        let mdm = if down > up && down > 0.0 { down } else { 0.0 };
        let tr = self.tr.update(&tr);
        let pdm = self.pdm.update(&pdm);
        let mdm = self.mdm.update(&mdm);
        let (tr, pdm, mdm) = (tr?, pdm?, mdm?);
        let (plus_di, minus_di) = if tr > 0.0 {
            (100.0 * pdm / tr, 100.0 * mdm / tr)
        } else {
            (0.0, 0.0)
        };
        let sum = plus_di + minus_di;
        let dx = if sum > 0.0 {
            100.0 * (plus_di - minus_di).abs() / sum
        } else {
            0.0
        };
        let adx = self.adx.update(&dx)?;
        Some(AdxOut {
            adx,
            plus_di,
            minus_di,
        })
    }
    fn warmup(&self) -> usize {
        2 * self.tr.warmup()
    }
    fn reset(&mut self) {
        self.prev = None;
        self.tr.reset();
        self.pdm.reset();
        self.mdm.reset();
        self.adx.reset();
    }
}

/// Kaufman efficiency ratio `|cₜ − cₜ₋ₙ| / Σ|Δc|`, 0–1; `None` when the price did not move.
#[derive(Debug, Clone)]
pub struct EfficiencyRatio {
    closes: Ring<f64>,
    moves: Window,
}

impl EfficiencyRatio {
    /// Over `n` changes (`n + 1` closes; default 30).
    pub fn new(n: usize) -> Self {
        Self {
            closes: Ring::new(n.max(1) + 1),
            moves: Window::new(n.max(1)),
        }
    }
}

impl Indicator for EfficiencyRatio {
    type Input = f64;
    type Output = f64;
    fn update(&mut self, c: &f64) -> Option<f64> {
        if let Some(prev) = self.closes.back(0) {
            self.moves.push((c - prev).abs());
        }
        self.closes.push(*c);
        if !self.closes.is_full() {
            return None;
        }
        let first = self.closes.front()?;
        let path = self.moves.sum();
        // Guards against a rolling sum that should be zero but carries rounding residue.
        let tiny = f64::EPSILON * c.abs() * self.moves.n() as f64;
        (path > tiny).then(|| ((c - first).abs() / path).min(1.0))
    }
    fn warmup(&self) -> usize {
        self.closes.cap()
    }
    fn reset(&mut self) {
        self.closes.clear();
        self.moves.reset();
    }
}
