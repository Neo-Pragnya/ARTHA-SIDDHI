//! Volatility estimators: close-to-close, range-based (research/02 §3), `EwmaVar` and `RealizedVar`.
//!
//! Annualised volatilities use `periods` steps per year (252 for daily bars).

use crate::indicator::Indicator;
use crate::ring::Window;
use artha_core::market::Bar;

/// Sessions per year used to annualise daily estimators.
pub const SESSIONS_PER_YEAR: f64 = 252.0;
/// One-minute steps per year used to annualise intraday realised volatility (`252 × 390`).
pub const MINUTES_PER_YEAR: f64 = 252.0 * 390.0;

/// Close-to-close volatility: sample std of `n` log returns × √periods (annualised, fraction).
#[derive(Debug, Clone)]
pub struct HvCloseClose {
    prev: Option<f64>,
    w: Window,
    periods: f64,
}

impl HvCloseClose {
    /// Over `n` daily returns (default 20), annualised with 252.
    pub fn new(n: usize) -> Self {
        Self::with_periods(n, SESSIONS_PER_YEAR)
    }

    /// Over `n` returns, annualised with `periods` steps per year.
    pub fn with_periods(n: usize, periods: f64) -> Self {
        Self {
            prev: None,
            w: Window::new(n.max(2)),
            periods,
        }
    }
}

impl Indicator for HvCloseClose {
    type Input = f64;
    type Output = f64;
    fn update(&mut self, c: &f64) -> Option<f64> {
        let p = self.prev.replace(*c)?;
        self.w.push((c / p).ln());
        self.w
            .is_full()
            .then(|| (self.w.var_sample() * self.periods).sqrt())
    }
    fn warmup(&self) -> usize {
        self.w.n() + 1
    }
    fn reset(&mut self) {
        self.prev = None;
        self.w.reset();
    }
}

/// Which single-bar range estimator a `RangeVol` averages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RangeKind {
    Parkinson,
    GarmanKlass,
    RogersSatchell,
}

fn rs_term(b: &Bar) -> f64 {
    (b.h / b.c).ln() * (b.h / b.o).ln() + (b.l / b.c).ln() * (b.l / b.o).ln()
}

/// Mean of a per-bar variance term over `n` bars, annualised: √(mean · periods).
#[derive(Debug, Clone)]
struct RangeVol {
    kind: RangeKind,
    w: Window,
    periods: f64,
}

impl RangeVol {
    fn new(kind: RangeKind, n: usize) -> Self {
        Self {
            kind,
            w: Window::new(n),
            periods: SESSIONS_PER_YEAR,
        }
    }

    fn update(&mut self, b: &Bar) -> Option<f64> {
        let hl = (b.h / b.l).ln();
        let term = match self.kind {
            RangeKind::Parkinson => hl * hl / (4.0 * std::f64::consts::LN_2),
            RangeKind::GarmanKlass => {
                let co = (b.c / b.o).ln();
                0.5 * hl * hl - (2.0 * std::f64::consts::LN_2 - 1.0) * co * co
            }
            RangeKind::RogersSatchell => rs_term(b),
        };
        self.w.push(term);
        self.w
            .is_full()
            .then(|| (self.w.mean().max(0.0) * self.periods).sqrt())
    }
}

macro_rules! range_estimator {
    ($(#[$doc:meta])* $name:ident, $kind:expr) => {
        $(#[$doc])*
        #[derive(Debug, Clone)]
        pub struct $name {
            r: RangeVol,
        }

        impl $name {
            /// Over `n` daily bars (default 20), annualised with 252.
            pub fn new(n: usize) -> Self {
                Self { r: RangeVol::new($kind, n) }
            }
        }

        impl Indicator for $name {
            type Input = Bar;
            type Output = f64;
            fn update(&mut self, b: &Bar) -> Option<f64> {
                self.r.update(b)
            }
            fn warmup(&self) -> usize {
                self.r.w.n()
            }
            fn reset(&mut self) {
                self.r.w.reset();
            }
        }
    };
}

range_estimator!(
    /// Parkinson volatility `√(mean(ln(H/L)²) / (4 ln 2) · 252)`.
    HvParkinson,
    RangeKind::Parkinson
);
range_estimator!(
    /// Garman–Klass volatility `√(mean(½ln(H/L)² − (2ln2−1)ln(C/O)²) · 252)` (floored at 0).
    HvGarmanKlass,
    RangeKind::GarmanKlass
);
range_estimator!(
    /// Rogers–Satchell volatility `√(mean(ln(H/C)ln(H/O) + ln(L/C)ln(L/O)) · 252)`.
    HvRogersSatchell,
    RangeKind::RogersSatchell
);

/// Yang–Zhang volatility `√((σ²_o + k·σ²_c + (1−k)·σ²_RS) · 252)`, `k = 0.34 / (1.34 + (n+1)/(n−1))`;
/// σ²_o and σ²_c are sample variances of overnight and open-to-close log returns.
#[derive(Debug, Clone)]
pub struct HvYangZhang {
    prev_close: Option<f64>,
    overnight: Window,
    oc: Window,
    rs: Window,
    k: f64,
}

impl HvYangZhang {
    /// Over `n ≥ 2` daily bars (default 20); needs one earlier bar for the first overnight return.
    pub fn new(n: usize) -> Self {
        let n = n.max(2);
        let nf = n as f64;
        Self {
            prev_close: None,
            overnight: Window::new(n),
            oc: Window::new(n),
            rs: Window::new(n),
            k: 0.34 / (1.34 + (nf + 1.0) / (nf - 1.0)),
        }
    }
}

impl Indicator for HvYangZhang {
    type Input = Bar;
    type Output = f64;
    fn update(&mut self, b: &Bar) -> Option<f64> {
        let pc = self.prev_close.replace(b.c)?;
        self.overnight.push((b.o / pc).ln());
        self.oc.push((b.c / b.o).ln());
        self.rs.push(rs_term(b));
        if !self.rs.is_full() {
            return None;
        }
        let var = self.overnight.var_sample()
            + self.k * self.oc.var_sample()
            + (1.0 - self.k) * self.rs.mean().max(0.0);
        Some((var.max(0.0) * SESSIONS_PER_YEAR).sqrt())
    }
    fn warmup(&self) -> usize {
        self.rs.n() + 1
    }
    fn reset(&mut self) {
        self.prev_close = None;
        self.overnight.reset();
        self.oc.reset();
        self.rs.reset();
    }
}

/// EWMA variance of log returns `σ²ₜ = λσ²ₜ₋₁ + (1−λ)r²ₜ`, seeded with the sample variance of the
/// first `seed` returns (docs/07 §2). Per-step variance (not annualised).
#[derive(Debug, Clone)]
pub struct EwmaVar {
    lambda: f64,
    seed: Window,
    var: Option<f64>,
}

impl EwmaVar {
    /// λ (default 0.94), seeded from the first 20 returns.
    pub fn new(lambda: f64) -> Self {
        Self::with_seed(lambda, 20)
    }

    /// λ with a seed window of `seed ≥ 2` returns.
    pub fn with_seed(lambda: f64, seed: usize) -> Self {
        Self {
            lambda,
            seed: Window::new(seed.max(2)),
            var: None,
        }
    }
}

impl Indicator for EwmaVar {
    type Input = f64;
    type Output = f64;
    fn update(&mut self, r: &f64) -> Option<f64> {
        if let Some(v) = self.var {
            self.var = Some(self.lambda * v + (1.0 - self.lambda) * r * r);
        } else {
            self.seed.push(*r);
            if self.seed.is_full() {
                self.var = Some(self.seed.var_sample());
            }
        }
        self.var
    }
    fn warmup(&self) -> usize {
        self.seed.n()
    }
    fn reset(&mut self) {
        self.seed.reset();
        self.var = None;
    }
}

/// Realised variance of a session: running sum of squared 5-minute log returns, the first return
/// measured from the first bar's open. Feed the session's 5-minute bars; `reset` at each open.
#[derive(Debug, Clone, Default)]
pub struct RealizedVar {
    prev: Option<f64>,
    sum: f64,
    count: u32,
}

impl RealizedVar {
    /// A fresh session sum.
    pub fn new() -> Self {
        Self::default()
    }

    /// Current sum, if at least one return has been seen.
    pub fn value(&self) -> Option<f64> {
        (self.count > 0).then_some(self.sum)
    }

    /// Returns counted so far.
    pub fn count(&self) -> u32 {
        self.count
    }
}

impl Indicator for RealizedVar {
    type Input = Bar;
    type Output = f64;
    fn update(&mut self, b: &Bar) -> Option<f64> {
        let base = self.prev.unwrap_or(b.o);
        let r = (b.c / base).ln();
        self.sum += r * r;
        self.count += 1;
        self.prev = Some(b.c);
        Some(self.sum)
    }
    fn warmup(&self) -> usize {
        1
    }
    fn reset(&mut self) {
        *self = Self::default();
    }
}
