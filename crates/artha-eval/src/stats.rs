//! Small numeric helpers shared by the metric modules: means, moments, percentiles, Wilson intervals.

use artha_core::eval::Interval;

/// Probability clip used by every log loss (docs/07 §7.3).
pub(crate) const P_CLIP: f64 = 1e-6;

/// z for the 90% Wilson interval (docs/07 §7.2).
pub(crate) const WILSON_Z: f64 = 1.645;

/// Arithmetic mean; `None` for an empty slice.
pub(crate) fn mean(xs: &[f64]) -> Option<f64> {
    if xs.is_empty() {
        None
    } else {
        Some(xs.iter().sum::<f64>() / xs.len() as f64)
    }
}

/// Sample standard deviation (divisor `n − 1`); `None` below two values.
pub(crate) fn sample_std(xs: &[f64]) -> Option<f64> {
    if xs.len() < 2 {
        return None;
    }
    let m = mean(xs)?;
    let ss: f64 = xs.iter().map(|x| (x - m) * (x - m)).sum();
    Some((ss / (xs.len() - 1) as f64).sqrt())
}

/// Sample variance (divisor `n − 1`); `None` below two values.
pub(crate) fn sample_var(xs: &[f64]) -> Option<f64> {
    sample_std(xs).map(|s| s * s)
}

/// Linear-interpolation percentile (type 7) of an ascending-sorted slice; `q` in `[0, 1]`.
pub(crate) fn percentile_sorted(sorted: &[f64], q: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let h = (sorted.len() - 1) as f64 * q.clamp(0.0, 1.0);
    let lo = h.floor() as usize;
    let hi = h.ceil() as usize;
    Some(sorted[lo] + (h - lo as f64) * (sorted[hi] - sorted[lo]))
}

/// Sorts a copy ascending (total order) and returns it.
pub(crate) fn sorted(xs: &[f64]) -> Vec<f64> {
    let mut v = xs.to_vec();
    v.sort_by(f64::total_cmp);
    v
}

/// Median; `None` for an empty slice.
pub(crate) fn median(xs: &[f64]) -> Option<f64> {
    percentile_sorted(&sorted(xs), 0.5)
}

/// Clips a probability to `[1e-6, 1 − 1e-6]`.
pub(crate) fn clip_p(p: f64) -> f64 {
    p.clamp(P_CLIP, 1.0 - P_CLIP)
}

/// 90% Wilson interval for `x` successes in `m` trials (docs/07 §7.2); `[0, 1]` when `m = 0`.
pub(crate) fn wilson(x: u32, m: u32) -> Interval {
    if m == 0 {
        return Interval { lo: 0.0, hi: 1.0 };
    }
    let (x, m) = (f64::from(x), f64::from(m));
    let z2 = WILSON_Z * WILSON_Z;
    let centre = (x + z2 / 2.0) / (m + z2);
    let half = WILSON_Z * (x * (m - x) / m + z2 / 4.0).sqrt() / (m + z2);
    Interval {
        lo: (centre - half).max(0.0),
        hi: (centre + half).min(1.0),
    }
}

/// Pearson correlation; `None` below two pairs or with zero variance on either side.
pub(crate) fn correlation(pairs: &[(f64, f64)]) -> Option<f64> {
    if pairs.len() < 2 {
        return None;
    }
    let n = pairs.len() as f64;
    let mx = pairs.iter().map(|p| p.0).sum::<f64>() / n;
    let my = pairs.iter().map(|p| p.1).sum::<f64>() / n;
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for &(x, y) in pairs {
        sxy += (x - mx) * (y - my);
        sxx += (x - mx) * (x - mx);
        syy += (y - my) * (y - my);
    }
    if sxx <= 0.0 || syy <= 0.0 {
        return None;
    }
    Some(sxy / (sxx * syy).sqrt())
}

/// Index of the largest value (first on ties); `None` for an empty slice.
pub(crate) fn argmax(xs: &[f64]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (i, &x) in xs.iter().enumerate() {
        match best {
            Some(b) if xs[b] >= x => {}
            _ => best = Some(i),
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moments_and_percentiles() {
        let xs = [1.0, 2.0, 3.0, 4.0];
        assert_eq!(mean(&xs), Some(2.5));
        assert!((sample_std(&xs).unwrap() - (5.0f64 / 3.0).sqrt()).abs() < 1e-12);
        assert_eq!(percentile_sorted(&xs, 0.5), Some(2.5));
        assert_eq!(percentile_sorted(&xs, 0.0), Some(1.0));
        assert_eq!(percentile_sorted(&xs, 1.0), Some(4.0));
        assert!((percentile_sorted(&xs, 0.05).unwrap() - 1.15).abs() < 1e-12);
        assert_eq!(median(&[3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(mean(&[]), None);
        assert_eq!(sample_std(&[1.0]), None);
    }

    #[test]
    fn wilson_known_values() {
        // x = 5, m = 10, z = 1.645: centre 0.5; half = 1.645·√(2.5 + 0.6765)/12.706 = 0.230 75.
        let i = wilson(5, 10);
        assert!((i.lo - 0.269_25).abs() < 1e-4, "{i:?}");
        assert!((i.hi - 0.730_75).abs() < 1e-4, "{i:?}");
        // x = 0, m = 20: lo 0, hi = z²/(m + z²) = 2.706/22.706 = 0.119 18.
        let j = wilson(0, 20);
        assert!(j.lo.abs() < 1e-12);
        assert!((j.hi - 0.119_18).abs() < 1e-4, "{j:?}");
    }

    #[test]
    fn correlation_and_argmax() {
        let c = correlation(&[(1.0, 2.0), (2.0, 4.0), (3.0, 6.0)]).unwrap();
        assert!((c - 1.0).abs() < 1e-12);
        assert_eq!(correlation(&[(1.0, 1.0), (1.0, 2.0)]), None);
        assert_eq!(argmax(&[0.1, 0.5, 0.5, 0.2]), Some(1));
        assert_eq!(argmax(&[]), None);
    }
}
