//! Session indicators: `SessionVwap`, `RvolTod`, `OpeningRange`, `Pivots` (docs/06 §2).

use crate::indicator::Indicator;
use crate::ring::Ring;
use artha_core::market::Bar;

/// Longest regular session in minutes.
pub const SESSION_MINUTES: usize = 390;

/// Cumulative session VWAP `Σ(vwapᵢ·vᵢ)/Σvᵢ`, dollars; `reset` at the open. `None` until volume trades.
#[derive(Debug, Clone, Default)]
pub struct SessionVwap {
    pv: f64,
    v: f64,
}

impl SessionVwap {
    /// A fresh session.
    pub fn new() -> Self {
        Self::default()
    }

    /// `Σ vwapᵢ·vᵢ` so far, dollars.
    pub fn dollar_volume(&self) -> f64 {
        self.pv
    }

    /// `Σ vᵢ` so far, shares.
    pub fn volume(&self) -> f64 {
        self.v
    }

    /// Current VWAP, if any volume has traded.
    pub fn value(&self) -> Option<f64> {
        (self.v > 0.0).then(|| self.pv / self.v)
    }
}

impl Indicator for SessionVwap {
    type Input = Bar;
    type Output = f64;
    fn update(&mut self, b: &Bar) -> Option<f64> {
        if b.v > 0.0 {
            self.pv += b.vwap * b.v;
            self.v += b.v;
        }
        self.value()
    }
    fn warmup(&self) -> usize {
        1
    }
    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Time-of-day relative volume: cumulative session volume at minute `m` ÷ the mean cumulative
/// volume at minute `m` over the previous `d` sessions. Input `(minute_of_session, volume)`;
/// call `end_session` after each session. Missing minutes carry the cumulative volume forward;
/// minutes a stored session did not have (early close) are left out of that minute's mean.
#[derive(Debug, Clone)]
pub struct RvolTod {
    d: usize,
    rows: Vec<f64>,
    row_len: Ring<u16>,
    next_row: usize,
    sums: Vec<f64>,
    counts: Vec<u32>,
    today: Vec<f64>,
    today_len: usize,
}

impl RvolTod {
    /// Over the previous `d` sessions (default 10).
    pub fn new(d: usize) -> Self {
        let d = d.max(1);
        Self {
            d,
            rows: vec![0.0; d * SESSION_MINUTES],
            row_len: Ring::new(d),
            next_row: 0,
            sums: vec![0.0; SESSION_MINUTES],
            counts: vec![0; SESSION_MINUTES],
            today: vec![0.0; SESSION_MINUTES],
            today_len: 0,
        }
    }

    /// Sessions stored (at most `d`).
    pub fn sessions(&self) -> usize {
        self.row_len.len()
    }

    /// Stores today's cumulative profile and starts a new session (no-op if nothing was fed).
    pub fn end_session(&mut self) {
        if self.today_len > 0 {
            let base = self.next_row * SESSION_MINUTES;
            if self.row_len.is_full() {
                let old_len = self.row_len.front().map_or(0, usize::from);
                for m in 0..old_len {
                    self.sums[m] -= self.rows[base + m];
                    self.counts[m] -= 1;
                }
            }
            for m in 0..self.today_len {
                self.rows[base + m] = self.today[m];
                self.sums[m] += self.today[m];
                self.counts[m] += 1;
            }
            self.row_len.push(self.today_len as u16);
            self.next_row = (self.next_row + 1) % self.d;
        }
        self.today_len = 0;
    }
}

impl Indicator for RvolTod {
    type Input = (u16, f64);
    type Output = f64;
    fn update(&mut self, &(m, v): &(u16, f64)) -> Option<f64> {
        let m = usize::from(m);
        if m >= SESSION_MINUTES || m + 1 < self.today_len {
            return None;
        }
        let v = v.max(0.0);
        if m + 1 == self.today_len {
            // The same minute fed again adds to it.
            self.today[m] += v;
        } else {
            let carried = if self.today_len == 0 {
                0.0
            } else {
                self.today[self.today_len - 1]
            };
            self.today[self.today_len..m].fill(carried);
            self.today[m] = carried + v;
            self.today_len = m + 1;
        }
        if self.row_len.len() < self.d || self.counts[m] == 0 {
            return None;
        }
        let mean = self.sums[m] / f64::from(self.counts[m]);
        (mean > 0.0).then(|| self.today[m] / mean)
    }
    fn warmup(&self) -> usize {
        self.d
    }
    fn reset(&mut self) {
        self.rows.fill(0.0);
        self.row_len.clear();
        self.next_row = 0;
        self.sums.fill(0.0);
        self.counts.fill(0);
        self.today_len = 0;
    }
}

/// Opening range: high and low of the bars with `minute_of_session < m`, fixed once minute `m − 1`
/// has closed (or the first later bar arrives). Input `(minute_of_session, bar)`.
#[derive(Debug, Clone)]
pub struct OpeningRange {
    m: u16,
    hi: f64,
    lo: f64,
    seen: bool,
    fixed: bool,
}

impl OpeningRange {
    /// Range of the first `m` minutes (default 15).
    pub fn new(m: u16) -> Self {
        Self {
            m: m.max(1),
            hi: f64::MIN,
            lo: f64::MAX,
            seen: false,
            fixed: false,
        }
    }
}

impl Indicator for OpeningRange {
    type Input = (u16, Bar);
    /// `(high, low)`, dollars.
    type Output = (f64, f64);
    fn update(&mut self, (min, b): &(u16, Bar)) -> Option<(f64, f64)> {
        if !self.fixed {
            if *min < self.m {
                self.hi = self.hi.max(b.h);
                self.lo = self.lo.min(b.l);
                self.seen = true;
                self.fixed = *min + 1 == self.m;
            } else {
                self.fixed = true;
            }
        }
        (self.fixed && self.seen).then_some((self.hi, self.lo))
    }
    fn warmup(&self) -> usize {
        usize::from(self.m)
    }
    fn reset(&mut self) {
        *self = Self::new(self.m);
    }
}

/// Pivots confirmed by one bar.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PivotOut {
    /// High of the bar `k` bars back, if it is a pivot high.
    pub high: Option<f64>,
    /// Low of the bar `k` bars back, if it is a pivot low.
    pub low: Option<f64>,
}

/// Confirmed swing pivots: the bar `k` bars back is a pivot high when its high strictly exceeds the
/// highs of the `k` bars on each side (low mirrored); confirmed `k` bars later.
#[derive(Debug, Clone)]
pub struct Pivots {
    k: usize,
    bars: Ring<(f64, f64)>,
}

impl Pivots {
    /// Pivots of strength `k` (default 3, on 5-minute bars).
    pub fn new(k: usize) -> Self {
        let k = k.max(1);
        Self {
            k,
            bars: Ring::new(2 * k + 1),
        }
    }
}

impl Indicator for Pivots {
    type Input = Bar;
    type Output = PivotOut;
    fn update(&mut self, b: &Bar) -> Option<PivotOut> {
        self.bars.push((b.h, b.l));
        if !self.bars.is_full() {
            return None;
        }
        let (ch, cl) = self.bars.get(self.k)?;
        let mut is_high = true;
        let mut is_low = true;
        for (i, (h, l)) in self.bars.iter().enumerate() {
            if i != self.k {
                is_high &= ch > h;
                is_low &= cl < l;
            }
        }
        Some(PivotOut {
            high: is_high.then_some(ch),
            low: is_low.then_some(cl),
        })
    }
    fn warmup(&self) -> usize {
        self.bars.cap()
    }
    fn reset(&mut self) {
        self.bars.clear();
    }
}
