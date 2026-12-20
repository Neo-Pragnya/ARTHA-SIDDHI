//! Soft regime labels (docs/07 §3, "State identity", WP-47): a membership row over the four labels for each
//! fitted state, built from how well that state's drift and volatility are known, and the probability floor.

use super::BULL_MAX_VOL;
use artha_core::inference::RegimeState;

/// Standard normal cumulative distribution `Φ(x)` (Abramowitz and Stegun 7.1.26 on `erfc`, |error| < 1.5e-7).
pub fn norm_cdf(x: f64) -> f64 {
    if x.is_nan() {
        return 0.5;
    }
    let z = x.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let poly = t
        * (0.254_829_592
            + t * (-0.284_496_736 + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    let erfc = poly * (-z * z).exp();
    if x >= 0.0 { 1.0 - 0.5 * erfc } else { 0.5 * erfc }
}

/// The parameters of one fitted state that its label membership depends on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StateParams {
    /// Mean daily log return `μ_r`.
    pub mu_r: f64,
    /// Variance of the daily log return `var_r`.
    pub var_r: f64,
    /// Mean daily `ln RV`, `μ_v`.
    pub mu_v: f64,
    /// Effective count `n_s = Σ_t γ_t(s)` of the last E-step (floored at 1 here).
    pub n: f64,
}

/// The label thresholds and the standard error of the log volatility.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LabelRule {
    /// Annualised volatility at or above which a state is Stress (`regime_stress_vol`, 0.30).
    pub stress_vol: f64,
    /// Annualised drift band separating Bull, Chop and Bear (`regime_drift_band`, 0.08).
    pub drift_band: f64,
    /// Standard error of the state's log annualised volatility (`regime_label_vol_se`, 0.10, log units).
    pub vol_se: f64,
}

/// Membership of one fitted state in the four labels, in `RegimeState::ALL` order (Bull, Chop, Bear, Stress):
///
/// ```text
/// D = 252·μ_r,  se_D = 252·√(var_r / n_s);   lv = μ_v/2 + ln√252,  se_lv = vol_se
/// p_stress = Φ((lv − ln stress_vol)/se_lv)    p_calm = Φ((ln 0.18 − lv)/se_lv)
/// p_bear = Φ((−band − D)/se_D)                p_bull = Φ((D − band)/se_D)
/// Stress = p_stress, Bear = (1 − p_stress)·p_bear, Bull = (1 − p_stress)·p_bull·p_calm, Chop = the rest
/// ```
///
/// Entries are in `[0, 1]` and sum to one. A zero `se` (or a non-finite input) gives the hard threshold.
pub fn membership(s: StateParams, rule: LabelRule) -> [f64; 4] {
    let n = if s.n.is_finite() { s.n.max(1.0) } else { 1.0 };
    let d = 252.0 * s.mu_r;
    let se_d = 252.0 * (s.var_r.max(0.0) / n).sqrt();
    let lv = s.mu_v / 2.0 + 252f64.sqrt().ln();
    let step = |z: f64, se: f64| {
        if se > 0.0 && se.is_finite() {
            norm_cdf(z / se)
        } else if z >= 0.0 {
            1.0
        } else {
            0.0
        }
    };
    let p_stress = step(lv - rule.stress_vol.ln(), rule.vol_se);
    // Hard rule: Bull needs vol < 0.18 strictly, so the calm step at exactly zero distance counts as not calm.
    let p_calm = if rule.vol_se > 0.0 {
        step(BULL_MAX_VOL.ln() - lv, rule.vol_se)
    } else {
        f64::from(u8::from(lv < BULL_MAX_VOL.ln()))
    };
    let p_bear = step(-rule.drift_band - d, se_d);
    let p_bull = step(d - rule.drift_band, se_d);
    let stress = p_stress.clamp(0.0, 1.0);
    let bear = ((1.0 - stress) * p_bear).clamp(0.0, 1.0);
    let bull = ((1.0 - stress) * p_bull * p_calm).clamp(0.0, 1.0);
    let chop = (1.0 - stress - bear - bull).max(0.0);
    let total = bull + chop + bear + stress;
    [bull / total, chop / total, bear / total, stress / total]
}

/// The label with the highest membership (first in `RegimeState::ALL` order on ties).
pub fn top_label(row: &[f64; 4]) -> RegimeState {
    let mut best = 0;
    for i in 1..4 {
        if row[i] > row[best] {
            best = i;
        }
    }
    RegimeState::ALL[best]
}

/// Label probabilities `probs[l] = Σ_s α_s·W[s][l]`, normalised, then mixed with the uniform distribution:
/// `(1 − ε)·probs + ε/4`, so no label is stated below `ε/4`. Uniform when `alpha` and `w` do not match.
pub fn label_probs(alpha: &[f64], w: &[[f64; 4]], floor: f64) -> [f64; 4] {
    let mut probs = [0.0f64; 4];
    if alpha.len() == w.len() && !w.is_empty() {
        for (a, row) in alpha.iter().zip(w) {
            for l in 0..4 {
                probs[l] += a * row[l];
            }
        }
    }
    let s: f64 = probs.iter().sum();
    if !(s > 0.0 && s.is_finite()) {
        return [0.25; 4];
    }
    let eps = floor.clamp(0.0, 1.0);
    probs.map(|p| (1.0 - eps) * p / s + eps / 4.0)
}
