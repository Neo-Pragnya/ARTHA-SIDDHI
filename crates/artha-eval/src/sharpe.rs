//! Sharpe, Sortino, probabilistic and deflated Sharpe ratios of daily returns (docs/11 §3, §4.2–4.3).

use crate::stats::{mean, sample_std, sample_var};
use statrs::distribution::{ContinuousCDF, Normal};

/// Trading sessions per year used to annualise.
pub const SESSIONS_PER_YEAR: f64 = 252.0;

/// Fewest daily returns for which a Sharpe-type ratio is reported.
pub const MIN_RETURNS: usize = 10;

/// Euler–Mascheroni constant.
const EULER_GAMMA: f64 = std::f64::consts::EULER_GAMMA;

/// Non-annualised Sharpe of daily returns: `mean / sample std`; `None` below `MIN_RETURNS` or at zero spread.
pub fn sharpe_daily(returns: &[f64]) -> Option<f64> {
    if returns.len() < MIN_RETURNS {
        return None;
    }
    let s = sample_std(returns)?;
    if s <= 0.0 || !s.is_finite() {
        return None;
    }
    Some(mean(returns)? / s)
}

/// Annualised Sharpe: `sharpe_daily × √252` (risk-free rate 0).
pub fn sharpe(returns: &[f64]) -> Option<f64> {
    sharpe_daily(returns).map(|s| s * SESSIONS_PER_YEAR.sqrt())
}

/// Annualised Sortino: `mean(ρ) / √mean(min(ρ, 0)²) × √252`; `None` below `MIN_RETURNS` or with no losing day.
pub fn sortino(returns: &[f64]) -> Option<f64> {
    if returns.len() < MIN_RETURNS {
        return None;
    }
    let down = returns.iter().map(|r| r.min(0.0).powi(2)).sum::<f64>() / returns.len() as f64;
    if down <= 0.0 {
        return None;
    }
    Some(mean(returns)? / down.sqrt() * SESSIONS_PER_YEAR.sqrt())
}

/// Sample skewness `m₃ / m₂^1.5` and (non-excess) kurtosis `m₄ / m₂²` with population moments.
fn skew_kurt(xs: &[f64]) -> Option<(f64, f64)> {
    let m = mean(xs)?;
    let n = xs.len() as f64;
    let (mut m2, mut m3, mut m4) = (0.0, 0.0, 0.0);
    for &x in xs {
        let d = x - m;
        m2 += d * d;
        m3 += d * d * d;
        m4 += d * d * d * d;
    }
    let (m2, m3, m4) = (m2 / n, m3 / n, m4 / n);
    if m2 <= 0.0 {
        return None;
    }
    Some((m3 / m2.powf(1.5), m4 / (m2 * m2)))
}

/// Probabilistic Sharpe ratio: probability that the true daily Sharpe exceeds `sr_star` (non-annualised).
///
/// `PSR = Φ((ŜR − SR*)·√(D−1) / √(1 − γ₃ŜR + (γ₄−1)/4·ŜR²))` (Bailey and López de Prado 2012), with
/// `ŜR = sharpe_daily(returns)`, `γ₃`, `γ₄` the sample skewness and kurtosis. `None` below `MIN_RETURNS`,
/// at zero spread, or when the variance term is not positive.
pub fn psr(returns: &[f64], sr_star: f64) -> Option<f64> {
    let sr = sharpe_daily(returns)?;
    let (g3, g4) = skew_kurt(returns)?;
    let var = 1.0 - g3 * sr + (g4 - 1.0) / 4.0 * sr * sr;
    if var <= 0.0 || !var.is_finite() || !sr_star.is_finite() {
        return None;
    }
    let z = (sr - sr_star) * ((returns.len() - 1) as f64).sqrt() / var.sqrt();
    Some(Normal::standard().cdf(z))
}

/// Expected maximum Sharpe of `n` trials under the null with Sharpe variance `v` (non-annualised).
///
/// `SR₀ = √V·((1−γ)Φ⁻¹(1 − 1/N) + γΦ⁻¹(1 − 1/(N·e)))`; 0 for `N ≤ 1`.
pub fn expected_max_sharpe(n: usize, v: f64) -> f64 {
    if n <= 1 || v <= 0.0 || !v.is_finite() {
        return 0.0;
    }
    let nf = n as f64;
    let z = Normal::standard();
    v.sqrt()
        * ((1.0 - EULER_GAMMA) * z.inverse_cdf(1.0 - 1.0 / nf)
            + EULER_GAMMA * z.inverse_cdf(1.0 - 1.0 / (nf * std::f64::consts::E)))
}

/// Deflated Sharpe ratio: `PSR(SR₀)` with `SR₀` the expected maximum Sharpe of the trials.
///
/// `trial_sharpes` are the non-annualised Sharpe ratios of every configuration tried (this one
/// included); `N` is their count and `V` their sample variance. With `N ≤ 1` this is `PSR(0)`.
pub fn deflated_sharpe(returns: &[f64], trial_sharpes: &[f64]) -> Option<f64> {
    let finite: Vec<f64> = trial_sharpes.iter().copied().filter(|s| s.is_finite()).collect();
    let v = sample_var(&finite).unwrap_or(0.0);
    psr(returns, expected_max_sharpe(finite.len(), v))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Twelve daily returns with known moments (computed independently below).
    const R: [f64; 12] = [
        0.010, -0.004, 0.006, 0.002, -0.008, 0.012, 0.003, -0.001, 0.007, -0.005, 0.004, 0.009,
    ];

    #[test]
    fn sharpe_and_sortino_by_hand() {
        // mean = 0.035/12; sample variance by the two-pass formula.
        let m = R.iter().sum::<f64>() / 12.0;
        let var = R.iter().map(|x| (x - m).powi(2)).sum::<f64>() / 11.0;
        let sr = m / var.sqrt();
        assert!((sharpe_daily(&R).unwrap() - sr).abs() < 1e-12);
        assert!((sharpe(&R).unwrap() - sr * 252f64.sqrt()).abs() < 1e-10);
        let dd = (0.004f64.powi(2) + 0.008f64.powi(2) + 0.001f64.powi(2) + 0.005f64.powi(2)) / 12.0;
        assert!((sortino(&R).unwrap() - m / dd.sqrt() * 252f64.sqrt()).abs() < 1e-10);
    }

    #[test]
    fn psr_against_independent_value() {
        // Independent evaluation of the formula: moments computed here, Φ through erfc rather than
        // through Normal::cdf.
        let n = R.len() as f64;
        let m = R.iter().sum::<f64>() / n;
        let s = (R.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
        let m2 = R.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n;
        let m3 = R.iter().map(|x| (x - m).powi(3)).sum::<f64>() / n;
        let m4 = R.iter().map(|x| (x - m).powi(4)).sum::<f64>() / n;
        let (g3, g4) = (m3 / m2.powf(1.5), m4 / (m2 * m2));
        let sr = m / s;
        let z = sr * (n - 1.0).sqrt() / (1.0 - g3 * sr + (g4 - 1.0) / 4.0 * sr * sr).sqrt();
        let phi = 0.5 * statrs::function::erf::erfc(-z / std::f64::consts::SQRT_2);
        let got = psr(&R, 0.0).unwrap();
        assert!((got - phi).abs() < 1e-12, "{got} vs {phi}");
        // Sanity: a positive mean gives PSR(0) above one half.
        assert!(got > 0.5 && got < 1.0);
    }

    #[test]
    fn psr_reference_point() {
        // Symmetric returns ±a around mean μ have γ₃ = 0, γ₄ = 1; then PSR(0) = Φ(ŜR·√(D−1)).
        let r: Vec<f64> = (0..20).map(|i| if i % 2 == 0 { 0.011 } else { -0.009 }).collect();
        let sr = sharpe_daily(&r).unwrap();
        let expect = Normal::standard().cdf(sr * 19f64.sqrt());
        assert!((psr(&r, 0.0).unwrap() - expect).abs() < 1e-12);
    }

    #[test]
    fn expected_max_sharpe_known_value() {
        // N = 10, V = 1: (1−γ)Φ⁻¹(0.9) + γΦ⁻¹(1 − 1/(10e)) = 0.4228·1.28155 + 0.5772·1.78953.
        let z09 = 1.281_551_565_545;
        let z2 = Normal::standard().inverse_cdf(1.0 - 1.0 / (10.0 * std::f64::consts::E));
        assert!((z2 - 1.7894).abs() < 1e-3, "{z2}");
        let expect = (1.0 - EULER_GAMMA) * z09 + EULER_GAMMA * z2;
        assert!((expected_max_sharpe(10, 1.0) - expect).abs() < 1e-9);
        assert_eq!(expected_max_sharpe(1, 1.0), 0.0);
    }

    #[test]
    fn psr_and_dsr_match_python_reference() {
        // Computed with Python's standard library (math.erfc, statistics.NormalDist.inv_cdf) from
        // the same formulas: ŜR = 0.459644565258748, γ₃ = −0.2825348, γ₄ = 1.9402531;
        // SR₀ for the five trials below = 0.0700490368016206.
        assert!((psr(&R, 0.0).unwrap() - 0.919_791_093_767_573_2).abs() < 1e-9);
        let trials = [0.05, 0.12, 0.2, 0.08, 0.15];
        let v = sample_var(&trials).unwrap();
        assert!((expected_max_sharpe(5, v) - 0.070_049_036_801_620_6).abs() < 1e-9);
        assert!((deflated_sharpe(&R, &trials).unwrap() - 0.882_927_903_600_019_2).abs() < 1e-9);
    }

    #[test]
    fn dsr_bounded_by_psr() {
        let trials = [0.05, 0.12, 0.2, 0.08, 0.15];
        let dsr = deflated_sharpe(&R, &trials).unwrap();
        let p0 = psr(&R, 0.0).unwrap();
        assert!(dsr <= p0, "{dsr} > {p0}");
        assert!(dsr < p0, "more than one trial with spread must deflate");
        assert_eq!(deflated_sharpe(&R, &[0.1]), psr(&R, 0.0));
        assert_eq!(deflated_sharpe(&R, &[]), psr(&R, 0.0));
    }

    #[test]
    fn minimum_sample_and_degenerate_inputs() {
        assert_eq!(sharpe(&R[..9]), None);
        assert_eq!(psr(&R[..9], 0.0), None);
        assert_eq!(sharpe(&[0.01; 15]), None);
        let all_up: Vec<f64> = (0..15).map(|i| 0.001 * f64::from(i + 1)).collect();
        assert_eq!(sortino(&all_up), None);
    }
}
