//! Market and sector factor minute returns of one day (docs/05 §2), from the `Factor` stream keyed
//! by `(day, factor index)`.
//!
//! ```text
//! f_t   = μ_M(regime)/(252·390) + σ_M,d·(m_M(τ_t) − m_M(τ_{t−1})) + σ_M,d · √u_t · z_t     z ~ t(6), unit variance
//! s_k,t = 0.4 · σ_M,d · √u_t · z_k,t                                                    (no drift, no day type)
//! ```
//!
//! Pre-market minutes carry only the shock term, with their 15% share of the variance budget.

use crate::profile::Cursor;
use crate::regime::MarketDay;
use crate::rng::{Draw, Stream};
use crate::seasonal::DayShape;

/// Number of sector factors.
pub const SECTORS: usize = 11;
/// Sector factor volatility relative to the market factor.
pub const SECTOR_VOL: f64 = 0.4;

/// Factor log returns per generated minute.
#[derive(Debug, Clone, PartialEq)]
pub struct FactorPaths {
    /// Market factor `f_t`.
    pub market: Vec<f64>,
    /// Sector factors `s_k,t`, `k` = 0–10.
    pub sectors: Vec<Vec<f64>>,
}

impl FactorPaths {
    /// Generates the factor paths of the day with stream key `day_key`.
    pub fn generate(seed: u64, day_key: u64, m: &MarketDay, shape: &DayShape) -> Self {
        let n = shape.len();
        let mut market = Vec::with_capacity(n);
        let mut d = Draw::new(seed, Stream::Factor, day_key, 0);
        let mut cur = Cursor::new(&m.profile);
        for t in 0..n {
            let shock = m.sigma * shape.sd_share[t] * d.t6_unit();
            if t < shape.n_pre {
                market.push(shock);
            } else {
                let drift = m.drift_per_min + m.sigma * cur.step(&m.profile, shape.tau_end[t]);
                market.push(drift + shock);
            }
        }
        let sectors = (0..SECTORS)
            .map(|k| {
                let mut d = Draw::new(seed, Stream::Factor, day_key, k as u64 + 1);
                let s = SECTOR_VOL * m.sigma;
                (0..n).map(|t| s * shape.sd_share[t] * d.t6_unit()).collect()
            })
            .collect();
        Self { market, sectors }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regime::{Chain, MarketOverride, MarketState, draw_day};

    #[test]
    fn factor_day_variance_matches_sigma() {
        let shape = DayShape::new(390, true);
        let chain = Chain::new(1.0, None);
        let (mut ss, mut ssec, mut n) = (0.0, 0.0, 0.0);
        for day in 0..400u64 {
            let m = draw_day(
                5,
                day,
                &chain,
                MarketState { regime: None, h: 0.0 },
                MarketOverride::default(),
            );
            let f = FactorPaths::generate(5, day, &m, &shape);
            assert_eq!(f.market.len(), 540);
            assert_eq!(f.sectors.len(), 11);
            // Shock-only variance of the pre-market relative to σ².
            let pre: f64 = f.market[..150].iter().map(|x| x * x).sum::<f64>() / (m.sigma * m.sigma);
            ss += pre;
            let sec: f64 = f.sectors[3][150..].iter().map(|x| x * x).sum::<f64>() / (m.sigma * m.sigma);
            ssec += sec;
            n += 1.0;
        }
        assert!(
            (ss / n - 0.15).abs() < 0.02,
            "pre-market variance share {}",
            ss / n
        );
        assert!(
            (ssec / n - 0.16).abs() < 0.02,
            "sector variance share {}",
            ssec / n
        );
    }
}
