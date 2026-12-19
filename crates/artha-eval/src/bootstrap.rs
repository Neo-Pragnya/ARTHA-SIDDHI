//! Stationary bootstrap over sessions for the expectancy interval (docs/11 §4.1).

use crate::stats::{percentile_sorted, sorted};
use artha_core::eval::Interval;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Mean block length of the stationary bootstrap, sessions.
pub const MEAN_BLOCK: f64 = 5.0;

/// Replications of the stationary bootstrap.
pub const BOOTSTRAP_REPS: u32 = 2_000;

/// Fewest sessions for which an interval is reported.
pub const MIN_SESSIONS: usize = 10;

/// 90% interval (5th and 95th percentile) of the mean of per-session values by a stationary bootstrap.
///
/// `per_session[s]` holds the values (R of trades) of session `s` in session order; sessions without
/// trades are empty vectors and still take part in the resampling. Each replication draws as many
/// sessions as there are, in blocks with geometric lengths of mean `mean_block` (wrapping around), and
/// takes the mean over all values of the drawn sessions; replications that draw no value are skipped.
/// Deterministic for a seed. `None` with fewer than `MIN_SESSIONS` sessions, no values, `reps = 0` or
/// `mean_block < 1`.
pub fn stationary_bootstrap_ci(
    per_session: &[Vec<f64>],
    mean_block: f64,
    reps: u32,
    seed: u64,
) -> Option<Interval> {
    let s = per_session.len();
    if s < MIN_SESSIONS || reps == 0 || !mean_block.is_finite() || mean_block < 1.0 {
        return None;
    }
    if per_session.iter().all(Vec::is_empty) {
        return None;
    }
    let sums: Vec<f64> = per_session.iter().map(|v| v.iter().sum()).collect();
    let counts: Vec<usize> = per_session.iter().map(Vec::len).collect();
    let p_new = 1.0 / mean_block;
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut means = Vec::with_capacity(reps as usize);
    for _ in 0..reps {
        let mut idx = rng.random_range(0..s);
        let (mut total, mut n) = (0.0, 0usize);
        for k in 0..s {
            if k > 0 {
                if rng.random::<f64>() < p_new {
                    idx = rng.random_range(0..s);
                } else {
                    idx = (idx + 1) % s;
                }
            }
            total += sums[idx];
            n += counts[idx];
        }
        if n > 0 {
            means.push(total / n as f64);
        }
    }
    let m = sorted(&means);
    Some(Interval {
        lo: percentile_sorted(&m, 0.05)?,
        hi: percentile_sorted(&m, 0.95)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Vec<f64>> {
        (0..20)
            .map(|d| {
                (0..(d % 4))
                    .map(|k| f64::from((d * 7 + k * 3) % 11) / 5.0 - 0.8)
                    .collect()
            })
            .collect()
    }

    #[test]
    fn deterministic_for_a_seed() {
        let s = sample();
        let a = stationary_bootstrap_ci(&s, MEAN_BLOCK, BOOTSTRAP_REPS, 7).unwrap();
        let b = stationary_bootstrap_ci(&s, MEAN_BLOCK, BOOTSTRAP_REPS, 7).unwrap();
        assert_eq!(a, b);
        let c = stationary_bootstrap_ci(&s, MEAN_BLOCK, BOOTSTRAP_REPS, 8).unwrap();
        assert_ne!(a, c);
    }

    #[test]
    fn contains_sample_mean() {
        let s = sample();
        let all: Vec<f64> = s.iter().flatten().copied().collect();
        let m = all.iter().sum::<f64>() / all.len() as f64;
        for seed in 0..20 {
            let i = stationary_bootstrap_ci(&s, MEAN_BLOCK, BOOTSTRAP_REPS, seed).unwrap();
            assert!(i.lo <= m && m <= i.hi, "seed {seed}: {i:?} vs {m}");
            assert!(i.lo < i.hi);
        }
    }

    #[test]
    fn none_below_minimum() {
        let s = sample();
        assert!(stationary_bootstrap_ci(&s[..9], MEAN_BLOCK, 100, 1).is_none());
        assert!(stationary_bootstrap_ci(&vec![Vec::new(); 12], MEAN_BLOCK, 100, 1).is_none());
        assert!(stationary_bootstrap_ci(&s, 0.5, 100, 1).is_none());
        assert!(stationary_bootstrap_ci(&s, MEAN_BLOCK, 0, 1).is_none());
    }

    #[test]
    fn constant_values_give_a_point() {
        let s: Vec<Vec<f64>> = (0..12).map(|_| vec![0.5, 0.5]).collect();
        let i = stationary_bootstrap_ci(&s, MEAN_BLOCK, 200, 3).unwrap();
        assert!((i.lo - 0.5).abs() < 1e-12 && (i.hi - 0.5).abs() < 1e-12);
    }
}
