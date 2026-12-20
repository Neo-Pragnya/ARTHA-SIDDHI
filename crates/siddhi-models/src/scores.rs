//! Probability scores (docs/07 §7.3): Brier, log loss, reliability with expected calibration error, and the
//! multi-class scores of the day-type posterior.

use crate::calibration::{Z90, wilson};
use artha_core::eval::{Interval, ReliabilityBin};

/// Clip applied to probabilities in log losses.
pub const LOG_LOSS_CLIP: f64 = 1e-6;

/// Brier score with its base-rate baseline and skill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrierScore {
    /// `mean((p − y)²)`.
    pub brier: f64,
    /// `p̄(1 − p̄)`, the score of always stating the base rate.
    pub baseline: f64,
    /// `1 − brier/baseline` (0 when the baseline is 0).
    pub skill: f64,
    /// Cases.
    pub n: usize,
}

/// Log loss with its base-rate baseline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogLossScore {
    /// `−mean(y·ln p + (1−y)·ln(1−p))`, `p` clipped to `[1e-6, 1 − 1e-6]`.
    pub loss: f64,
    /// The same with `p = p̄`.
    pub baseline: f64,
    /// Cases.
    pub n: usize,
}

/// A reliability table and its expected calibration error.
#[derive(Debug, Clone, PartialEq)]
pub struct Reliability {
    /// Ten equal-width bins of stated probability (empty bins have `n = 0`).
    pub bins: Vec<ReliabilityBin>,
    /// `Σ (n_b/n)·|stated_b − observed_b|`.
    pub ece: f64,
}

fn base_rate(y: &[bool]) -> f64 {
    if y.is_empty() {
        0.0
    } else {
        y.iter().filter(|b| **b).count() as f64 / y.len() as f64
    }
}

fn yv(b: bool) -> f64 {
    if b { 1.0 } else { 0.0 }
}

/// Brier score of stated probabilities `p` against outcomes `y` (same length; extra items ignored).
pub fn brier(p: &[f64], y: &[bool]) -> BrierScore {
    let n = p.len().min(y.len());
    if n == 0 {
        return BrierScore {
            brier: 0.0,
            baseline: 0.0,
            skill: 0.0,
            n: 0,
        };
    }
    let b = p.iter().zip(y).map(|(p, y)| (p - yv(*y)).powi(2)).sum::<f64>() / n as f64;
    let pb = base_rate(&y[..n]);
    let b0 = pb * (1.0 - pb);
    BrierScore {
        brier: b,
        baseline: b0,
        skill: if b0 > 0.0 { 1.0 - b / b0 } else { 0.0 },
        n,
    }
}

fn ll(p: f64, y: bool) -> f64 {
    let p = p.clamp(LOG_LOSS_CLIP, 1.0 - LOG_LOSS_CLIP);
    if y { -p.ln() } else { -(1.0 - p).ln() }
}

/// Binary log loss of `p` against `y`, with the base-rate baseline.
pub fn log_loss(p: &[f64], y: &[bool]) -> LogLossScore {
    let n = p.len().min(y.len());
    if n == 0 {
        return LogLossScore {
            loss: 0.0,
            baseline: 0.0,
            n: 0,
        };
    }
    let pb = base_rate(&y[..n]);
    let loss = p.iter().zip(y).map(|(p, y)| ll(*p, *y)).sum::<f64>() / n as f64;
    let baseline = y[..n].iter().map(|y| ll(pb, *y)).sum::<f64>() / n as f64;
    LogLossScore { loss, baseline, n }
}

/// Reliability table over ten equal-width bins (90% Wilson intervals) and the expected calibration error.
pub fn reliability(p: &[f64], y: &[bool]) -> Reliability {
    const BINS: usize = 10;
    let n = p.len().min(y.len());
    let mut cnt = [0u32; BINS];
    let mut sum_p = [0.0f64; BINS];
    let mut hits = [0u32; BINS];
    for (pi, yi) in p.iter().zip(y).take(n) {
        let b = ((pi.clamp(0.0, 1.0) * BINS as f64) as usize).min(BINS - 1);
        cnt[b] += 1;
        sum_p[b] += pi;
        hits[b] += u32::from(*yi);
    }
    let mut ece = 0.0;
    let bins = (0..BINS)
        .map(|b| {
            let c = cnt[b];
            let (mean_stated, observed) = if c > 0 {
                (sum_p[b] / f64::from(c), f64::from(hits[b]) / f64::from(c))
            } else {
                (0.0, 0.0)
            };
            if n > 0 {
                ece += f64::from(c) / n as f64 * (mean_stated - observed).abs();
            }
            let (lo, hi) = wilson(hits[b], c, Z90);
            ReliabilityBin {
                lo: b as f64 / BINS as f64,
                hi: (b + 1) as f64 / BINS as f64,
                n: c,
                mean_stated,
                observed,
                ci: Interval { lo, hi },
            }
        })
        .collect();
    Reliability { bins, ece }
}

/// Multi-class log loss of probability vectors against label indices (probabilities clipped at `1e-6`).
pub fn multiclass_log_loss(probs: &[&[f64]], labels: &[usize]) -> f64 {
    let n = probs.len().min(labels.len());
    if n == 0 {
        return 0.0;
    }
    probs
        .iter()
        .zip(labels)
        .map(|(p, &l)| -p.get(l).copied().unwrap_or(0.0).clamp(LOG_LOSS_CLIP, 1.0).ln())
        .sum::<f64>()
        / n as f64
}

/// Share of cases whose most probable class (first on ties) is the label.
pub fn top1_accuracy(probs: &[&[f64]], labels: &[usize]) -> f64 {
    let n = probs.len().min(labels.len());
    if n == 0 {
        return 0.0;
    }
    let hits = probs
        .iter()
        .zip(labels)
        .filter(|(p, l)| {
            let mut best = 0;
            for i in 1..p.len() {
                if p[i] > p[best] {
                    best = i;
                }
            }
            best == **l
        })
        .count();
    hits as f64 / n as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brier_and_log_loss_hand_values() {
        let p = [0.9, 0.2, 0.6, 0.5];
        let y = [true, false, false, true];
        let b = brier(&p, &y);
        assert!((b.brier - (0.01 + 0.04 + 0.36 + 0.25) / 4.0).abs() < 1e-15);
        assert!((b.baseline - 0.25).abs() < 1e-15);
        assert!((b.skill - (1.0 - 0.165 / 0.25)).abs() < 1e-12);
        let l = log_loss(&p, &y);
        let want = -(0.9f64.ln() + 0.8f64.ln() + 0.4f64.ln() + 0.5f64.ln()) / 4.0;
        assert!((l.loss - want).abs() < 1e-12);
        assert!((l.baseline - 2f64.ln()).abs() < 1e-12);
        // clipping
        assert!(log_loss(&[0.0], &[true]).loss < 14.0);
    }

    #[test]
    fn reliability_bins_and_ece() {
        let p = [0.05, 0.05, 0.95, 0.95, 0.55];
        let y = [false, false, true, false, true];
        let r = reliability(&p, &y);
        assert_eq!(r.bins.len(), 10);
        assert_eq!(r.bins[0].n, 2);
        assert_eq!(r.bins[9].n, 2);
        assert_eq!(r.bins[5].n, 1);
        assert_eq!(r.bins[9].observed, 0.5);
        let want = (2.0 * 0.05 + 2.0 * 0.45 + 1.0 * 0.45) / 5.0;
        assert!((r.ece - want).abs() < 1e-12);
        assert_eq!(reliability(&[1.0], &[true]).bins[9].n, 1);
    }

    #[test]
    fn multiclass_scores() {
        let a = [0.7, 0.2, 0.1];
        let b = [0.1, 0.3, 0.6];
        let probs: Vec<&[f64]> = vec![&a, &b];
        assert_eq!(top1_accuracy(&probs, &[0, 1]), 0.5);
        let want = -(0.7f64.ln() + 0.3f64.ln()) / 2.0;
        assert!((multiclass_log_loss(&probs, &[0, 1]) - want).abs() < 1e-12);
    }
}
