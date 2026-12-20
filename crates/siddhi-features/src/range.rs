//! Range and band indicators: `TrueRange`, `Atr`, `Donchian`, `Bollinger`, `Keltner`, `Squeeze` (docs/06 §2).

use crate::indicator::Indicator;
use crate::ma::{Ema, Wilder};
use crate::ring::{MonoDeque, Window};
use artha_core::market::Bar;

/// True range `max(h − l, |h − c₋₁|, |l − c₋₁|)`, dollars; the first bar (no previous close) gives `h − l`.
#[derive(Debug, Clone, Default)]
pub struct TrueRange {
    prev_close: Option<f64>,
}

impl TrueRange {
    /// A fresh true range.
    pub fn new() -> Self {
        Self::default()
    }
}

impl Indicator for TrueRange {
    type Input = Bar;
    type Output = f64;
    fn update(&mut self, b: &Bar) -> Option<f64> {
        let tr = match self.prev_close {
            Some(pc) => (b.h - b.l).max((b.h - pc).abs()).max((b.l - pc).abs()),
            None => b.h - b.l,
        };
        self.prev_close = Some(b.c);
        Some(tr)
    }
    fn warmup(&self) -> usize {
        1
    }
    fn reset(&mut self) {
        self.prev_close = None;
    }
}

/// Average true range: Wilder(n) of the true range, dollars.
#[derive(Debug, Clone)]
pub struct Atr {
    tr: TrueRange,
    w: Wilder,
}

impl Atr {
    /// ATR of period `n` (default 14).
    pub fn new(n: usize) -> Self {
        Self {
            tr: TrueRange::new(),
            w: Wilder::new(n),
        }
    }

    /// Current value, if warm.
    pub fn value(&self) -> Option<f64> {
        self.w.value()
    }
}

impl Indicator for Atr {
    type Input = Bar;
    type Output = f64;
    fn update(&mut self, b: &Bar) -> Option<f64> {
        let tr = self.tr.update(b)?;
        self.w.update(&tr)
    }
    fn warmup(&self) -> usize {
        self.w.warmup()
    }
    fn reset(&mut self) {
        self.tr.reset();
        self.w.reset();
    }
}

/// Donchian channel output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DonchianOut {
    /// Highest high of the window, dollars.
    pub high: f64,
    /// Lowest low of the window, dollars.
    pub low: f64,
}

/// Highest high and lowest low of the last `n` bars (current bar included).
#[derive(Debug, Clone)]
pub struct Donchian {
    hi: MonoDeque,
    lo: MonoDeque,
    n: usize,
}

impl Donchian {
    /// Over `n` bars (default 20).
    pub fn new(n: usize) -> Self {
        Self {
            hi: MonoDeque::max(n),
            lo: MonoDeque::min(n),
            n: n.max(1),
        }
    }
}

impl Indicator for Donchian {
    type Input = Bar;
    type Output = DonchianOut;
    fn update(&mut self, b: &Bar) -> Option<DonchianOut> {
        let high = self.hi.push(b.h);
        let low = self.lo.push(b.l);
        (self.hi.count() >= self.n as u64).then_some(DonchianOut { high, low })
    }
    fn warmup(&self) -> usize {
        self.n
    }
    fn reset(&mut self) {
        self.hi.reset();
        self.lo.reset();
    }
}

/// Bollinger band output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BollingerOut {
    /// SMA(n) of close.
    pub mid: f64,
    /// `mid + k·σ`.
    pub upper: f64,
    /// `mid − k·σ`.
    pub lower: f64,
    /// `(c − lower) / (upper − lower)`; `None` when the bands have zero width.
    pub pctb: Option<f64>,
    /// `(upper − lower) / mid`; `None` when `mid` is not positive.
    pub bandwidth: Option<f64>,
}

/// Bollinger bands on closes: SMA(n) ± k·σ, σ the population standard deviation (research/02 §4.2).
#[derive(Debug, Clone)]
pub struct Bollinger {
    w: Window,
    k: f64,
}

impl Bollinger {
    /// Bands of `n` closes and `k` deviations (default 20, 2).
    pub fn new(n: usize, k: f64) -> Self {
        Self { w: Window::new(n), k }
    }
}

impl Indicator for Bollinger {
    type Input = f64;
    type Output = BollingerOut;
    fn update(&mut self, c: &f64) -> Option<BollingerOut> {
        self.w.push(*c);
        if !self.w.is_full() {
            return None;
        }
        let mid = self.w.mean();
        let half = self.k * self.w.var_pop().sqrt();
        let (upper, lower) = (mid + half, mid - half);
        let width = upper - lower;
        Some(BollingerOut {
            mid,
            upper,
            lower,
            pctb: (width > 0.0).then(|| (c - lower) / width),
            bandwidth: (mid > 0.0).then(|| width / mid),
        })
    }
    fn warmup(&self) -> usize {
        self.w.n()
    }
    fn reset(&mut self) {
        self.w.reset();
    }
}

/// Keltner channel output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeltnerOut {
    /// EMA(n) of close.
    pub mid: f64,
    /// `mid + m·ATR(n)`.
    pub upper: f64,
    /// `mid − m·ATR(n)`.
    pub lower: f64,
}

/// Keltner channels: EMA(n) of close ± m·ATR(n).
#[derive(Debug, Clone)]
pub struct Keltner {
    ema: Ema,
    atr: Atr,
    m: f64,
}

impl Keltner {
    /// Channels of period `n` and multiplier `m` (default 20, 1.5).
    pub fn new(n: usize, m: f64) -> Self {
        Self {
            ema: Ema::new(n),
            atr: Atr::new(n),
            m,
        }
    }
}

impl Indicator for Keltner {
    type Input = Bar;
    type Output = KeltnerOut;
    fn update(&mut self, b: &Bar) -> Option<KeltnerOut> {
        let mid = self.ema.update(&b.c);
        let atr = self.atr.update(b);
        let (mid, atr) = (mid?, atr?);
        Some(KeltnerOut {
            mid,
            upper: mid + self.m * atr,
            lower: mid - self.m * atr,
        })
    }
    fn warmup(&self) -> usize {
        self.ema.warmup().max(self.atr.warmup())
    }
    fn reset(&mut self) {
        self.ema.reset();
        self.atr.reset();
    }
}

/// Squeeze: Bollinger(20, 2) inside Keltner(20, 1.5) (`bb_upper < kc_upper` and `bb_lower > kc_lower`).
#[derive(Debug, Clone)]
pub struct Squeeze {
    bb: Bollinger,
    kc: Keltner,
}

impl Default for Squeeze {
    fn default() -> Self {
        Self::new(20, 2.0, 20, 1.5)
    }
}

impl Squeeze {
    /// Squeeze of Bollinger(`bn`, `bk`) inside Keltner(`kn`, `km`).
    pub fn new(bn: usize, bk: f64, kn: usize, km: f64) -> Self {
        Self {
            bb: Bollinger::new(bn, bk),
            kc: Keltner::new(kn, km),
        }
    }
}

impl Indicator for Squeeze {
    type Input = Bar;
    type Output = bool;
    fn update(&mut self, b: &Bar) -> Option<bool> {
        let bb = self.bb.update(&b.c);
        let kc = self.kc.update(b);
        let (bb, kc) = (bb?, kc?);
        Some(bb.upper < kc.upper && bb.lower > kc.lower)
    }
    fn warmup(&self) -> usize {
        self.bb.warmup().max(self.kc.warmup())
    }
    fn reset(&mut self) {
        self.bb.reset();
        self.kc.reset();
    }
}
