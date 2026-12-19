//! Moving averages: `Sma`, `Ema` and `Wilder` (docs/06 §2).

use crate::indicator::Indicator;
use crate::ring::Window;

/// Simple moving average of the last `n` values; units of the input.
#[derive(Debug, Clone)]
pub struct Sma {
    w: Window,
}

impl Sma {
    /// SMA over `n` values.
    pub fn new(n: usize) -> Self {
        Self { w: Window::new(n) }
    }
}

impl Indicator for Sma {
    type Input = f64;
    type Output = f64;
    fn update(&mut self, x: &f64) -> Option<f64> {
        self.w.push(*x);
        self.w.is_full().then(|| self.w.mean())
    }
    fn warmup(&self) -> usize {
        self.w.n()
    }
    fn reset(&mut self) {
        self.w.reset();
    }
}

/// Exponential smoother with factor `alpha`, seeded by the simple mean of its first `n` values.
#[derive(Debug, Clone)]
struct Smoother {
    n: usize,
    alpha: f64,
    count: usize,
    seed: f64,
    value: Option<f64>,
}

impl Smoother {
    fn new(n: usize, alpha: f64) -> Self {
        Self {
            n: n.max(1),
            alpha,
            count: 0,
            seed: 0.0,
            value: None,
        }
    }

    fn update(&mut self, x: f64) -> Option<f64> {
        if let Some(v) = self.value {
            self.value = Some(v + self.alpha * (x - v));
        } else {
            self.seed += x;
            self.count += 1;
            if self.count == self.n {
                self.value = Some(self.seed / self.n as f64);
            }
        }
        self.value
    }

    fn reset(&mut self) {
        self.count = 0;
        self.seed = 0.0;
        self.value = None;
    }
}

/// Exponential moving average, `α = 2/(n+1)`, seeded by the SMA of the first `n` values.
#[derive(Debug, Clone)]
pub struct Ema {
    s: Smoother,
}

impl Ema {
    /// EMA of period `n`.
    pub fn new(n: usize) -> Self {
        Self {
            s: Smoother::new(n, 2.0 / (n as f64 + 1.0)),
        }
    }

    /// Current value, if warm.
    pub fn value(&self) -> Option<f64> {
        self.s.value
    }
}

impl Indicator for Ema {
    type Input = f64;
    type Output = f64;
    fn update(&mut self, x: &f64) -> Option<f64> {
        self.s.update(*x)
    }
    fn warmup(&self) -> usize {
        self.s.n
    }
    fn reset(&mut self) {
        self.s.reset();
    }
}

/// Wilder smoothing, `α = 1/n`, seeded by the SMA of the first `n` values.
#[derive(Debug, Clone)]
pub struct Wilder {
    s: Smoother,
}

impl Wilder {
    /// Wilder average of period `n`.
    pub fn new(n: usize) -> Self {
        Self {
            s: Smoother::new(n, 1.0 / n.max(1) as f64),
        }
    }

    /// Current value, if warm.
    pub fn value(&self) -> Option<f64> {
        self.s.value
    }
}

impl Indicator for Wilder {
    type Input = f64;
    type Output = f64;
    fn update(&mut self, x: &f64) -> Option<f64> {
        self.s.update(*x)
    }
    fn warmup(&self) -> usize {
        self.s.n
    }
    fn reset(&mut self) {
        self.s.reset();
    }
}
