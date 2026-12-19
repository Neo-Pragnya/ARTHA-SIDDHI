//! Day-type table and drift-profile parameters (docs/05 §4).
//!
//! Weights by episode (tilted by the regime: TrendUp × trend-up tilt, TrendDown × trend-down tilt,
//! Range × range tilt, renormalised):
//!
//! | Episode | SpikeFade | TrendUp | PlungeRecover | TrendDown | Range |
//! |---|---|---|---|---|---|
//! | Neutral | 0.10 | 0.15 | 0.10 | 0.15 | 0.50 |
//! | Rally | 0.12 | 0.40 | 0.13 | 0.05 | 0.30 |
//! | Selloff | 0.10 | 0.06 | 0.14 | 0.40 | 0.30 |
//! | BlowOff | 0.65 | 0.02 | 0.03 | 0.25 | 0.05 |
//! | Bottom | 0.05 | 0.20 | 0.30 | 0.10 | 0.35 |
//! | Consolidation | 0.05 | 0.08 | 0.05 | 0.07 | 0.75 |
//!
//! Catalyst overrides (not tilted): credible positive → TrendUp 0.45, SpikeFade 0.25, Range 0.15,
//! PlungeRecover 0.10, TrendDown 0.05; credible negative → the mirror; low credibility → SpikeFade
//! 0.70, TrendUp 0.10, Range 0.10, TrendDown 0.10.
//!
//! | Day type | Knots | Noise scale `ν` |
//! |---|---|---|
//! | TrendUp | `(0,0) → (1, A)`, `A ~ U(1.0, 2.2)`; p = 0.6 one pullback retracing `U(0.25, 0.40)` of the progress, from `τ ~ U(0.25, 0.70)`, lasting `U(0.04, 0.10)` | 0.80 |
//! | TrendDown | mirror of TrendUp | 0.80 |
//! | SpikeFade | `(0,0) → (τ_p, A) → (τ_f, ρA) → (1, ρA)`; `A ~ U(1.2, 2.5)`, `τ_p ~ U(0.04, 0.20)`, `τ_f ~ U(0.45, 0.85)`, `ρ ~ U(−0.30, 0.35)` | 0.90 |
//! | PlungeRecover | mirror of SpikeFade | 0.90 |
//! | Range | `m ≡ 0`, pull toward the running session mean, half-life 45 minutes | 0.70 |

use artha_core::inference::PatternKind;

/// Day types in table column order.
pub const COLUMNS: [PatternKind; 5] = PatternKind::INTRADAY;

/// Column weights by episode, in `COLUMNS` order.
pub fn episode_weights(episode: PatternKind) -> [f64; 5] {
    match episode {
        PatternKind::Rally => [0.12, 0.40, 0.13, 0.05, 0.30],
        PatternKind::Selloff => [0.10, 0.06, 0.14, 0.40, 0.30],
        PatternKind::BlowOff => [0.65, 0.02, 0.03, 0.25, 0.05],
        PatternKind::Bottom => [0.05, 0.20, 0.30, 0.10, 0.35],
        PatternKind::Consolidation => [0.05, 0.08, 0.05, 0.07, 0.75],
        _ => [0.10, 0.15, 0.10, 0.15, 0.50],
    }
}

/// Catalyst override, credible and positive.
pub const CATALYST_POSITIVE: [f64; 5] = [0.25, 0.45, 0.10, 0.05, 0.15];
/// Catalyst override, credible and negative (the mirror of the positive row).
pub const CATALYST_NEGATIVE: [f64; 5] = [0.10, 0.05, 0.25, 0.45, 0.15];
/// Catalyst override, low credibility (promotion).
pub const CATALYST_PROMOTION: [f64; 5] = [0.70, 0.10, 0.0, 0.10, 0.10];
/// Credibility below which a catalyst counts as low-credibility.
pub const LOW_CREDIBILITY: f64 = 0.5;

/// Applies the regime tilts to a weight row.
pub fn tilt(mut w: [f64; 5], up: f64, down: f64, range: f64) -> [f64; 5] {
    w[1] *= up;
    w[3] *= down;
    w[4] *= range;
    let s: f64 = w.iter().sum();
    w.map(|x| x / s)
}

/// Noise scale `ν` of a day type.
pub fn noise_scale(day_type: PatternKind) -> f64 {
    match day_type {
        PatternKind::TrendUp | PatternKind::TrendDown => 0.80,
        PatternKind::SpikeFade | PatternKind::PlungeRecover => 0.90,
        _ => 0.70,
    }
}

/// TrendUp amplitude `A ~ U(1.0, 2.2)`.
pub const TREND_AMPLITUDE: (f64, f64) = (1.0, 2.2);
/// Probability of one pullback on a trend day.
pub const PULLBACK_P: f64 = 0.6;
/// Pullback retracement fraction of the progress so far.
pub const PULLBACK_RETRACE: (f64, f64) = (0.25, 0.40);
/// Pullback start fraction of the session.
pub const PULLBACK_START: (f64, f64) = (0.25, 0.70);
/// Pullback length as a fraction of the session.
pub const PULLBACK_LEN: (f64, f64) = (0.04, 0.10);
/// SpikeFade amplitude `A ~ U(1.2, 2.5)`.
pub const SPIKE_AMPLITUDE: (f64, f64) = (1.2, 2.5);
/// SpikeFade peak time `τ_p`.
pub const SPIKE_PEAK: (f64, f64) = (0.04, 0.20);
/// SpikeFade end-of-fade time `τ_f`.
pub const SPIKE_FADE_END: (f64, f64) = (0.45, 0.85);
/// SpikeFade retained fraction `ρ`.
pub const SPIKE_RETAIN: (f64, f64) = (-0.30, 0.35);
/// Range-day pull half-life, minutes.
pub const RANGE_HALF_LIFE_MIN: f64 = 45.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_sum_to_one() {
        for e in PatternKind::MULTIDAY {
            assert!((episode_weights(e).iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
        for w in [CATALYST_POSITIVE, CATALYST_NEGATIVE, CATALYST_PROMOTION] {
            assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
        let t = tilt(episode_weights(PatternKind::Neutral), 1.3, 0.7, 1.0);
        assert!((t.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert!(t[1] > t[3]);
    }
}
