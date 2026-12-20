//! Test helpers: a seeded bar generator, tolerance checks and naive building blocks.

use artha_core::calendar::{Calendar, UsEquityCalendar, et_instant};
use artha_core::market::Bar;
use artha_core::time::{MINUTE_MS, Session, TradingDay, Ts};

/// Deterministic xorshift generator (tests only).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    /// Uniform in [0, 1).
    pub fn f(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Uniform in [a, b).
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.f()
    }
}

/// Random draws for one bar.
#[derive(Debug, Clone, Copy)]
pub struct Draw {
    pub ret: f64,
    pub gap: f64,
    pub up: f64,
    pub dn: f64,
    pub vol: f64,
    pub zero: bool,
}

/// A valid bar from a previous close and random draws; `zero` makes a flat no-trade bar.
pub fn make_bar(ts: Ts, prev: f64, d: Draw, s: Session) -> Bar {
    if d.zero {
        return Bar {
            ts,
            o: prev,
            h: prev,
            l: prev,
            c: prev,
            v: 0.0,
            vwap: prev,
            n: 0,
            session: s,
        };
    }
    let o = prev * d.gap.exp();
    let c = o * d.ret.exp();
    let h = o.max(c) * (1.0 + d.up);
    let l = o.min(c) * (1.0 - d.dn);
    Bar {
        ts,
        o,
        h,
        l,
        c,
        v: d.vol,
        vwap: (o + h + l + c) / 4.0,
        n: 1 + (d.vol / 100.0) as u32,
        session: s,
    }
}

/// Bars one minute apart from a list of draws, starting at `start`.
pub fn bars_from_draws(start: f64, draws: &[Draw]) -> Vec<Bar> {
    let mut prev = start;
    draws
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let ts = Ts(1_700_000_040_000 + i as i64 * MINUTE_MS);
            let b = make_bar(ts, prev, *d, Session::Regular);
            prev = b.c;
            b
        })
        .collect()
}

/// `n` random bars one minute apart, with flat no-trade bars, zero-range bars and gaps.
pub fn random_bars(seed: u64, n: usize) -> Vec<Bar> {
    let mut r = Rng::new(seed);
    let start = r.range(5.0, 50.0);
    let draws: Vec<Draw> = (0..n)
        .map(|_| {
            let kind = r.f();
            let mut d = Draw {
                ret: r.range(-0.02, 0.02),
                gap: 0.0,
                up: r.range(0.0, 0.01),
                dn: r.range(0.0, 0.01),
                vol: r.range(100.0, 10_000.0),
                zero: false,
            };
            if kind < 0.05 {
                d.zero = true;
            } else if kind < 0.08 {
                (d.ret, d.up, d.dn) = (0.0, 0.0, 0.0);
            } else if kind > 0.9 {
                d.gap = r.range(-0.03, 0.03);
            }
            d
        })
        .collect();
    bars_from_draws(start, &draws)
}

/// One trading day of one-minute bars: 150 pre-market, all regular and 30 post-market minutes.
pub fn day_bars(day: TradingDay, seed: u64, start: f64) -> Vec<Bar> {
    let mut r = Rng::new(seed);
    let regular = i64::from(UsEquityCalendar.session_bounds(day).regular_minutes());
    let pre = et_instant(day, 7, 0);
    let mut out = Vec::new();
    let mut prev = start;
    for i in 0..(150 + regular + 30) {
        let s = if i < 150 {
            Session::Pre
        } else if i < 150 + regular {
            Session::Regular
        } else {
            Session::Post
        };
        let vol = if s == Session::Regular {
            r.range(1_000.0, 20_000.0)
        } else {
            r.range(10.0, 500.0)
        };
        let d = Draw {
            ret: r.range(-0.003, 0.003),
            gap: 0.0,
            up: r.range(0.0, 0.002),
            dn: r.range(0.0, 0.002),
            vol,
            zero: false,
        };
        let bar = make_bar(pre.plus_minutes(i), prev, d, s);
        prev = bar.c;
        out.push(bar);
    }
    out
}

/// `n` consecutive trading days from `first` (or the next trading day).
pub fn trading_days(first: TradingDay, n: usize) -> Vec<TradingDay> {
    let cal = UsEquityCalendar;
    let mut d = if cal.is_trading_day(first) {
        first
    } else {
        cal.next_trading_day(first)
    };
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(d);
        d = cal.next_trading_day(d);
    }
    out
}

/// A random daily bar for `day` (open time 09:30 ET).
pub fn daily_bar(day: TradingDay, prev: f64, r: &mut Rng) -> Bar {
    let d = Draw {
        ret: r.range(-0.04, 0.04),
        gap: r.range(-0.01, 0.01),
        up: r.range(0.0, 0.02),
        dn: r.range(0.0, 0.02),
        vol: r.range(1e5, 1e6),
        zero: false,
    };
    make_bar(et_instant(day, 9, 30), prev, d, Session::Regular)
}

/// Relative closeness `|a − b| ≤ tol·max(|a|, |b|)` (absolute below 1e-12).
pub fn close(a: f64, b: f64, tol: f64) -> bool {
    let d = (a - b).abs();
    d <= tol * a.abs().max(b.abs()) || d < 1e-12
}

/// Asserts two optional series agree at 1e-9 relative.
#[track_caller]
pub fn assert_series(got: &[Option<f64>], want: &[Option<f64>], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        match (g, w) {
            (Some(g), Some(w)) => assert!(close(*g, *w, 1e-9), "{what}[{i}]: got {g}, want {w}"),
            (None, None) => {}
            _ => panic!("{what}[{i}]: got {g:?}, want {w:?}"),
        }
    }
}

/// Closed-form exponential average at every index: seeded by the mean of the first `n`, then
/// `(1−α)^k·seed + Σ α(1−α)^{t−j}·x_j` (independent of the recursive implementation).
pub fn naive_exp(xs: &[f64], n: usize, alpha: f64) -> Vec<Option<f64>> {
    (0..xs.len())
        .map(|t| {
            if t + 1 < n {
                return None;
            }
            let seed = xs[..n].iter().sum::<f64>() / n as f64;
            let mut v = (1.0 - alpha).powi((t + 1 - n) as i32) * seed;
            for (j, x) in xs.iter().enumerate().take(t + 1).skip(n) {
                v += alpha * (1.0 - alpha).powi((t - j) as i32) * x;
            }
            Some(v)
        })
        .collect()
}

/// Mean of a slice.
pub fn mean(xs: &[f64]) -> f64 {
    xs.iter().sum::<f64>() / xs.len() as f64
}

/// Two-pass variance with divisor `len − ddof`.
pub fn var(xs: &[f64], ddof: usize) -> f64 {
    let m = mean(xs);
    xs.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (xs.len() - ddof) as f64
}

/// Median of a slice (copy, sort).
pub fn median(xs: &[f64]) -> f64 {
    let mut v = xs.to_vec();
    v.sort_by(f64::total_cmp);
    let k = v.len();
    if k % 2 == 1 {
        v[k / 2]
    } else {
        (v[k / 2 - 1] + v[k / 2]) / 2.0
    }
}

/// Naive true range series.
pub fn naive_tr(bars: &[Bar]) -> Vec<f64> {
    bars.iter()
        .enumerate()
        .map(|(i, b)| {
            if i == 0 {
                b.h - b.l
            } else {
                let pc = bars[i - 1].c;
                (b.h - b.l).max((b.h - pc).abs()).max((b.l - pc).abs())
            }
        })
        .collect()
}

/// Applies `f` to every full trailing window of `n` items, `None` before.
pub fn windows<T, F: Fn(&[T]) -> Option<f64>>(xs: &[T], n: usize, f: F) -> Vec<Option<f64>> {
    (0..xs.len())
        .map(|t| if t + 1 < n { None } else { f(&xs[t + 1 - n..=t]) })
        .collect()
}
