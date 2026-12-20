//! Naive reference implementations (tests only): every value recomputed from the full history,
//! exponential averages in closed form, windows by two-pass formulas. Independent of the streaming code.

use crate::testutil::{mean, median, naive_exp, naive_tr, var, windows};
use artha_core::market::Bar;
use std::f64::consts::LN_2;

pub type Opt = Vec<Option<f64>>;

pub fn sma(xs: &[f64], n: usize) -> Opt {
    windows(xs, n, |w| Some(mean(w)))
}

pub fn ema(xs: &[f64], n: usize) -> Opt {
    naive_exp(xs, n, 2.0 / (n as f64 + 1.0))
}

pub fn wilder(xs: &[f64], n: usize) -> Opt {
    naive_exp(xs, n, 1.0 / n as f64)
}

pub fn rstd(xs: &[f64], n: usize) -> Opt {
    windows(xs, n, |w| Some(var(w, 1).sqrt()))
}

pub fn rmin(xs: &[f64], n: usize) -> Opt {
    windows(xs, n, |w| Some(w.iter().copied().fold(f64::INFINITY, f64::min)))
}

pub fn rmax(xs: &[f64], n: usize) -> Opt {
    windows(xs, n, |w| {
        Some(w.iter().copied().fold(f64::NEG_INFINITY, f64::max))
    })
}

pub fn rmedian(xs: &[f64], n: usize) -> Opt {
    windows(xs, n, |w| Some(median(w)))
}

pub fn zscore(xs: &[f64], n: usize) -> Opt {
    (0..xs.len())
        .map(|t| {
            if t < n {
                return None;
            }
            let w = &xs[t - n..t];
            let sd = var(w, 1).sqrt();
            (sd > 1e-12 * mean(w).abs()).then(|| (xs[t] - mean(w)) / sd)
        })
        .collect()
}

pub fn robustz(xs: &[f64], n: usize) -> Opt {
    (0..xs.len())
        .map(|t| {
            if t < n {
                return None;
            }
            let w = &xs[t - n..t];
            let med = median(w);
            let dev: Vec<f64> = w.iter().map(|x| (x - med).abs()).collect();
            let mad = median(&dev);
            (mad > 0.0).then(|| (xs[t] - med) / (1.4826 * mad))
        })
        .collect()
}

pub fn atr(bars: &[Bar], n: usize) -> Opt {
    wilder(&naive_tr(bars), n)
}

/// Shifts a series computed on `xs[1..]` back to the indices of `xs`.
fn shift1(v: Opt) -> Opt {
    std::iter::once(None).chain(v).collect()
}

pub fn rsi(xs: &[f64], n: usize) -> Opt {
    let d: Vec<f64> = xs.windows(2).map(|w| w[1] - w[0]).collect();
    let g = wilder(&d.iter().map(|x| x.max(0.0)).collect::<Vec<_>>(), n);
    let l = wilder(&d.iter().map(|x| (-x).max(0.0)).collect::<Vec<_>>(), n);
    let v: Opt = g
        .iter()
        .zip(&l)
        .map(|(g, l)| match (g, l) {
            (Some(g), Some(l)) if *l == 0.0 => Some(if *g == 0.0 { 50.0 } else { 100.0 }),
            (Some(g), Some(l)) => Some(100.0 - 100.0 / (1.0 + g / l)),
            _ => None,
        })
        .collect();
    if xs.is_empty() { v } else { shift1(v) }
}

pub fn macd(xs: &[f64], f: usize, s: usize, g: usize) -> Vec<Option<(f64, f64, f64)>> {
    let ef = ema(xs, f);
    let es = ema(xs, s);
    let start = f.max(s) - 1;
    let line: Vec<f64> = (start..xs.len())
        .map(|t| ef[t].unwrap() - es[t].unwrap())
        .collect();
    let sig = ema(&line, g);
    (0..xs.len())
        .map(|t| {
            if t < start {
                return None;
            }
            let m = line[t - start];
            sig[t - start].map(|sg| (m, sg, m - sg))
        })
        .collect()
}

pub fn adx(bars: &[Bar], n: usize) -> Vec<Option<(f64, f64, f64)>> {
    let mut tr = Vec::new();
    let mut pdm = Vec::new();
    let mut mdm = Vec::new();
    for w in bars.windows(2) {
        let (p, b) = (w[0], w[1]);
        tr.push((b.h - b.l).max((b.h - p.c).abs()).max((b.l - p.c).abs()));
        let up = b.h - p.h;
        let dn = p.l - b.l;
        pdm.push(if up > dn && up > 0.0 { up } else { 0.0 });
        mdm.push(if dn > up && dn > 0.0 { dn } else { 0.0 });
    }
    let (str_, sp, sm) = (wilder(&tr, n), wilder(&pdm, n), wilder(&mdm, n));
    let mut di = Vec::new();
    for j in 0..tr.len() {
        if let (Some(t), Some(p), Some(m)) = (str_[j], sp[j], sm[j]) {
            di.push(if t > 0.0 {
                (100.0 * p / t, 100.0 * m / t)
            } else {
                (0.0, 0.0)
            });
        }
    }
    let dx: Vec<f64> = di
        .iter()
        .map(|(p, m)| {
            if p + m > 0.0 {
                100.0 * (p - m).abs() / (p + m)
            } else {
                0.0
            }
        })
        .collect();
    let a = wilder(&dx, n);
    // di[k] belongs to bar index k + n (first DI after n changes).
    (0..bars.len())
        .map(|t| {
            let k = t.checked_sub(n)?;
            let ax = (*a.get(k)?)?;
            Some((ax, di[k].0, di[k].1))
        })
        .collect()
}

pub fn er(xs: &[f64], n: usize) -> Opt {
    windows(xs, n + 1, |w| {
        let path: f64 = w.windows(2).map(|p| (p[1] - p[0]).abs()).sum();
        (path > 0.0).then(|| (w[n] - w[0]).abs() / path)
    })
}

pub fn bollinger(xs: &[f64], n: usize, k: f64) -> Vec<Option<(f64, f64, f64, Option<f64>, Option<f64>)>> {
    (0..xs.len())
        .map(|t| {
            if t + 1 < n {
                return None;
            }
            let w = &xs[t + 1 - n..=t];
            let m = mean(w);
            let sd = var(w, 0).sqrt();
            let (u, l) = (m + k * sd, m - k * sd);
            let pctb = (u - l > 0.0).then(|| (xs[t] - l) / (u - l));
            Some((m, u, l, pctb, (m > 0.0).then(|| (u - l) / m)))
        })
        .collect()
}

pub fn keltner(bars: &[Bar], n: usize, m: f64) -> Vec<Option<(f64, f64, f64)>> {
    let c: Vec<f64> = bars.iter().map(|b| b.c).collect();
    let e = ema(&c, n);
    let a = atr(bars, n);
    e.iter()
        .zip(&a)
        .map(|(e, a)| Some((e.as_ref()?, a.as_ref()?)).map(|(e, a)| (*e, e + m * a, e - m * a)))
        .collect()
}

pub fn squeeze(bars: &[Bar]) -> Vec<Option<bool>> {
    let c: Vec<f64> = bars.iter().map(|b| b.c).collect();
    let bb = bollinger(&c, 20, 2.0);
    let kc = keltner(bars, 20, 1.5);
    bb.iter()
        .zip(&kc)
        .map(|(b, k)| match (b, k) {
            (Some(b), Some(k)) => Some(b.1 < k.1 && b.2 > k.2),
            _ => None,
        })
        .collect()
}

pub fn hv_cc(xs: &[f64], n: usize) -> Opt {
    let r: Vec<f64> = xs.windows(2).map(|w| (w[1] / w[0]).ln()).collect();
    let v = windows(&r, n, |w| Some((var(w, 1) * 252.0).sqrt()));
    if xs.is_empty() { v } else { shift1(v) }
}

pub fn parkinson(bars: &[Bar], n: usize) -> Opt {
    windows(bars, n, |w| {
        let s: f64 = w.iter().map(|b| (b.h / b.l).ln().powi(2)).sum();
        Some((s / (4.0 * LN_2) / n as f64 * 252.0).sqrt())
    })
}

pub fn garman_klass(bars: &[Bar], n: usize) -> Opt {
    windows(bars, n, |w| {
        let s: f64 = w
            .iter()
            .map(|b| 0.5 * (b.h / b.l).ln().powi(2) - (2.0 * LN_2 - 1.0) * (b.c / b.o).ln().powi(2))
            .sum();
        Some(((s / n as f64).max(0.0) * 252.0).sqrt())
    })
}

fn rs(b: &Bar) -> f64 {
    (b.h / b.c).ln() * (b.h / b.o).ln() + (b.l / b.c).ln() * (b.l / b.o).ln()
}

pub fn rogers_satchell(bars: &[Bar], n: usize) -> Opt {
    windows(bars, n, |w| {
        Some((w.iter().map(rs).sum::<f64>() / n as f64 * 252.0).sqrt())
    })
}

pub fn yang_zhang(bars: &[Bar], n: usize) -> Opt {
    let k = 0.34 / (1.34 + (n as f64 + 1.0) / (n as f64 - 1.0));
    windows(bars, n + 1, |w| {
        let o: Vec<f64> = w.windows(2).map(|p| (p[1].o / p[0].c).ln()).collect();
        let c: Vec<f64> = w[1..].iter().map(|b| (b.c / b.o).ln()).collect();
        let r = mean(&w[1..].iter().map(rs).collect::<Vec<_>>());
        Some(((var(&o, 1) + k * var(&c, 1) + (1.0 - k) * r) * 252.0).sqrt())
    })
}

pub fn ewma(rets: &[f64], lambda: f64, seed: usize) -> Opt {
    (0..rets.len())
        .map(|t| {
            if t + 1 < seed {
                return None;
            }
            let mut v = lambda.powi((t + 1 - seed) as i32) * var(&rets[..seed], 1);
            for (j, r) in rets.iter().enumerate().take(t + 1).skip(seed) {
                v += (1.0 - lambda) * lambda.powi((t - j) as i32) * r * r;
            }
            Some(v)
        })
        .collect()
}

pub fn realized(bars: &[Bar]) -> Opt {
    (0..bars.len())
        .map(|t| {
            let mut s = (bars[0].c / bars[0].o).ln().powi(2);
            for j in 1..=t {
                s += (bars[j].c / bars[j - 1].c).ln().powi(2);
            }
            Some(s)
        })
        .collect()
}

pub fn vwap(bars: &[Bar]) -> Opt {
    (0..bars.len())
        .map(|t| {
            let v: f64 = bars[..=t].iter().map(|b| b.v).sum();
            let pv: f64 = bars[..=t].iter().map(|b| b.vwap * b.v).sum();
            (v > 0.0).then(|| pv / v)
        })
        .collect()
}

pub fn pivots(bars: &[Bar], k: usize) -> Vec<Option<(Option<f64>, Option<f64>)>> {
    (0..bars.len())
        .map(|t| {
            if t < 2 * k {
                return None;
            }
            let c = bars[t - k];
            let others = (t - 2 * k..=t).filter(|&i| i != t - k).map(|i| bars[i]);
            let hi = others.clone().all(|b| c.h > b.h);
            let lo = others.clone().all(|b| c.l < b.l);
            Some((hi.then_some(c.h), lo.then_some(c.l)))
        })
        .collect()
}
