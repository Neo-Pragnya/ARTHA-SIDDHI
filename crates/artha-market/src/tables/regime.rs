//! Market regime tables (docs/05 §2).
//!
//! Transition matrix (rows = from, columns = to, in `RegimeState::ALL` order):
//!
//! | | Bull | Chop | Bear | Stress |
//! |---|---|---|---|---|
//! | **Bull** | 0.970 | 0.022 | 0.007 | 0.001 |
//! | **Chop** | 0.030 | 0.950 | 0.018 | 0.002 |
//! | **Bear** | 0.010 | 0.035 | 0.940 | 0.015 |
//! | **Stress** | 0.005 | 0.045 | 0.100 | 0.850 |
//!
//! | Regime | Factor drift (annual) | Factor volatility (annual) | `c_M` | Trend-up tilt | Trend-down tilt | Range tilt |
//! |---|---|---|---|---|---|---|
//! | Bull | +18% | 11% | 1.70 | 1.3 | 0.7 | 1.0 |
//! | Chop | 0% | 14% | 1.00 | 1.0 | 1.0 | 1.2 |
//! | Bear | −20% | 22% | 1.15 | 0.7 | 1.4 | 0.9 |
//! | Stress | −60% | 42% | 1.45 | 0.5 | 1.8 | 0.6 |

use artha_core::inference::RegimeState;

/// Daily transition matrix at `regime_speed = 1`.
pub const TRANSITION: [[f64; 4]; 4] = [
    [0.970, 0.022, 0.007, 0.001],
    [0.030, 0.950, 0.018, 0.002],
    [0.010, 0.035, 0.940, 0.015],
    [0.005, 0.045, 0.100, 0.850],
];

/// Per-regime parameters of the market factor and the day-type tilts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegimeParams {
    /// Annual factor drift (fraction).
    pub drift: f64,
    /// Annual factor volatility (fraction).
    pub vol: f64,
    /// Loading multiplier `c_M` on `β_i`.
    pub loading: f64,
    /// Weight multiplier on TrendUp days and Rally episodes.
    pub up_tilt: f64,
    /// Weight multiplier on TrendDown days and Selloff episodes.
    pub down_tilt: f64,
    /// Weight multiplier on Range days.
    pub range_tilt: f64,
}

/// Parameters of each regime in `RegimeState::ALL` order.
pub const PARAMS: [RegimeParams; 4] = [
    RegimeParams {
        drift: 0.18,
        vol: 0.11,
        loading: 1.70,
        up_tilt: 1.3,
        down_tilt: 0.7,
        range_tilt: 1.0,
    },
    RegimeParams {
        drift: 0.0,
        vol: 0.14,
        loading: 1.00,
        up_tilt: 1.0,
        down_tilt: 1.0,
        range_tilt: 1.2,
    },
    RegimeParams {
        drift: -0.20,
        vol: 0.22,
        loading: 1.15,
        up_tilt: 0.7,
        down_tilt: 1.4,
        range_tilt: 0.9,
    },
    RegimeParams {
        drift: -0.60,
        vol: 0.42,
        loading: 1.45,
        up_tilt: 0.5,
        down_tilt: 1.8,
        range_tilt: 0.6,
    },
];

/// Index of a regime in `RegimeState::ALL` order.
pub const fn index(r: RegimeState) -> usize {
    match r {
        RegimeState::Bull => 0,
        RegimeState::Chop => 1,
        RegimeState::Bear => 2,
        RegimeState::Stress => 3,
    }
}

/// Parameters of `r`.
pub const fn params(r: RegimeState) -> RegimeParams {
    PARAMS[index(r)]
}

/// The transition matrix with every off-diagonal entry scaled by `speed` and the diagonal absorbing
/// the change. `speed` must keep every diagonal entry non-negative (`speed ≤ 1/0.15`).
pub fn transition(speed: f64) -> [[f64; 4]; 4] {
    let mut m = TRANSITION;
    for (i, row) in m.iter_mut().enumerate() {
        let mut off = 0.0;
        for (j, p) in row.iter_mut().enumerate() {
            if i != j {
                *p *= speed;
                off += *p;
            }
        }
        row[i] = 1.0 - off;
    }
    m
}

/// Largest `regime_speed` that keeps every diagonal entry non-negative.
pub fn max_speed() -> f64 {
    let max_off = (0..4)
        .map(|i| (0..4).filter(|&j| j != i).map(|j| TRANSITION[i][j]).sum::<f64>())
        .fold(0.0_f64, f64::max);
    1.0 / max_off
}

/// Stationary distribution of a transition matrix (power iteration, fixed number of steps).
pub fn stationary(m: &[[f64; 4]; 4]) -> [f64; 4] {
    let mut p = [0.25; 4];
    for _ in 0..20_000 {
        let mut q = [0.0; 4];
        for (i, pi) in p.iter().enumerate() {
            for (j, qj) in q.iter_mut().enumerate() {
                *qj += pi * m[i][j];
            }
        }
        p = q;
    }
    let s: f64 = p.iter().sum();
    p.map(|x| x / s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_sum_to_one_at_any_speed() {
        for speed in [0.5, 1.0, 3.0, max_speed()] {
            for row in transition(speed) {
                assert!((row.iter().sum::<f64>() - 1.0).abs() < 1e-12);
                assert!(row.iter().all(|p| *p >= -1e-12));
            }
        }
        assert_eq!(transition(1.0), TRANSITION);
    }

    #[test]
    fn stationary_is_invariant() {
        let m = transition(1.0);
        let p = stationary(&m);
        for j in 0..4 {
            let pj: f64 = (0..4).map(|i| p[i] * m[i][j]).sum();
            assert!((pj - p[j]).abs() < 1e-12);
        }
    }
}
