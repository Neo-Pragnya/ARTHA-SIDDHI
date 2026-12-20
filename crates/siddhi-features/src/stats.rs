//! Rolling statistics: `RollingStd`, `RollingMinMax`, `RollingMedian`, `ZScore`, `RobustZ` (docs/06 §2).

use crate::indicator::Indicator;
use crate::ring::{MonoDeque, Ring, Window};

/// Sample standard deviation (divisor `n − 1`) of the last `n` values; units of the input.
#[derive(Debug, Clone)]
pub struct RollingStd {
    w: Window,
}

impl RollingStd {
    /// Over `n ≥ 2` values.
    pub fn new(n: usize) -> Self {
        Self {
            w: Window::new(n.max(2)),
        }
    }
}

impl Indicator for RollingStd {
    type Input = f64;
    type Output = f64;
    fn update(&mut self, x: &f64) -> Option<f64> {
        self.w.push(*x);
        self.w.is_full().then(|| self.w.var_sample().sqrt())
    }
    fn warmup(&self) -> usize {
        self.w.n()
    }
    fn reset(&mut self) {
        self.w.reset();
    }
}

/// Rolling minimum and maximum of the last `n` values (monotonic deques).
#[derive(Debug, Clone)]
pub struct RollingMinMax {
    lo: MonoDeque,
    hi: MonoDeque,
    n: usize,
}

impl RollingMinMax {
    /// Over `n` values.
    pub fn new(n: usize) -> Self {
        Self {
            lo: MonoDeque::min(n),
            hi: MonoDeque::max(n),
            n: n.max(1),
        }
    }
}

impl Indicator for RollingMinMax {
    type Input = f64;
    /// `(min, max)`.
    type Output = (f64, f64);
    fn update(&mut self, x: &f64) -> Option<(f64, f64)> {
        let lo = self.lo.push(*x);
        let hi = self.hi.push(*x);
        (self.hi.count() >= self.n as u64).then_some((lo, hi))
    }
    fn warmup(&self) -> usize {
        self.n
    }
    fn reset(&mut self) {
        self.lo.reset();
        self.hi.reset();
    }
}

/// Sorted copy of a ring's contents (the order-statistic buffer).
#[derive(Debug, Clone)]
struct Sorted {
    ring: Ring<f64>,
    sorted: Vec<f64>,
}

impl Sorted {
    fn new(n: usize) -> Self {
        Self {
            ring: Ring::new(n),
            sorted: Vec::with_capacity(n.max(1)),
        }
    }

    fn push(&mut self, x: f64) {
        if let Some(old) = self.ring.push(x)
            && let Ok(i) = self.sorted.binary_search_by(|v| v.total_cmp(&old))
        {
            self.sorted.remove(i);
        }
        let i = self.sorted.partition_point(|v| v.total_cmp(&x).is_lt());
        self.sorted.insert(i, x);
    }

    fn median(&self) -> f64 {
        median_of_sorted(&self.sorted)
    }

    fn clear(&mut self) {
        self.ring.clear();
        self.sorted.clear();
    }
}

fn median_of_sorted(s: &[f64]) -> f64 {
    let k = s.len();
    if k == 0 {
        f64::NAN
    } else if k % 2 == 1 {
        s[k / 2]
    } else {
        f64::midpoint(s[k / 2 - 1], s[k / 2])
    }
}

/// Rolling median of the last `n` values (mean of the two middle values when `n` is even).
#[derive(Debug, Clone)]
pub struct RollingMedian {
    s: Sorted,
}

impl RollingMedian {
    /// Over `n` values.
    pub fn new(n: usize) -> Self {
        Self { s: Sorted::new(n) }
    }
}

impl Indicator for RollingMedian {
    type Input = f64;
    type Output = f64;
    fn update(&mut self, x: &f64) -> Option<f64> {
        self.s.push(*x);
        self.s.ring.is_full().then(|| self.s.median())
    }
    fn warmup(&self) -> usize {
        self.s.ring.cap()
    }
    fn reset(&mut self) {
        self.s.clear();
    }
}

/// A standard deviation below this fraction of |mean| is treated as zero (rounding residue of a constant series).
pub const ZERO_SD: f64 = 1e-12;

/// `(x − mean) / std` against the previous `n` values (sample std; the current value is excluded).
/// `None` when that std is zero (see [`ZERO_SD`]).
#[derive(Debug, Clone)]
pub struct ZScore {
    w: Window,
}

impl ZScore {
    /// Against the previous `n ≥ 2` values.
    pub fn new(n: usize) -> Self {
        Self {
            w: Window::new(n.max(2)),
        }
    }
}

impl Indicator for ZScore {
    type Input = f64;
    type Output = f64;
    fn update(&mut self, x: &f64) -> Option<f64> {
        let out = if self.w.is_full() {
            let (sd, mean) = (self.w.var_sample().sqrt(), self.w.mean());
            (sd > ZERO_SD * mean.abs()).then(|| (x - mean) / sd)
        } else {
            None
        };
        self.w.push(*x);
        out
    }
    fn warmup(&self) -> usize {
        self.w.n() + 1
    }
    fn reset(&mut self) {
        self.w.reset();
    }
}

/// `(x − median) / (1.4826·MAD)` against the previous `n` values; `None` when the MAD is zero.
#[derive(Debug, Clone)]
pub struct RobustZ {
    s: Sorted,
    scratch: Vec<f64>,
}

impl RobustZ {
    /// Against the previous `n` values.
    pub fn new(n: usize) -> Self {
        Self {
            s: Sorted::new(n),
            scratch: Vec::with_capacity(n.max(1)),
        }
    }
}

impl Indicator for RobustZ {
    type Input = f64;
    type Output = f64;
    fn update(&mut self, x: &f64) -> Option<f64> {
        let out = if self.s.ring.is_full() {
            let med = self.s.median();
            self.scratch.clear();
            self.scratch.extend(self.s.sorted.iter().map(|v| (v - med).abs()));
            self.scratch.sort_unstable_by(f64::total_cmp);
            let mad = median_of_sorted(&self.scratch);
            (mad > 0.0).then(|| (x - med) / (1.4826 * mad))
        } else {
            None
        };
        self.s.push(*x);
        out
    }
    fn warmup(&self) -> usize {
        self.s.ring.cap() + 1
    }
    fn reset(&mut self) {
        self.s.clear();
    }
}
