//! The market level of one day (docs/05 §2): regime transition, daily log-volatility, the factor's
//! day type and drift profile, and the market gap — all from the `Regime` stream keyed by day.
//!
//! ```text
//! h_d   = 0.95 · h_{d−1} + 0.12 · ξ_d                      ξ ~ N(0,1)
//! σ_M,d = σ_M(regime) / √252 · exp(h_d − 0.5·Var[h])       Var[h] = 0.12² / (1 − 0.95²)
//! gap_M,d = 0.45 · σ_M,d · z
//! ```

use crate::profile::{self, Profile};
use crate::rng::{Draw, Stream};
use crate::tables::{day_type, regime};
use artha_core::inference::{PatternKind, RegimeState};

/// Persistence of the market log-volatility state.
pub const H_PHI: f64 = 0.95;
/// Innovation scale of the market log-volatility state.
pub const H_SIGMA: f64 = 0.12;
/// Stationary variance of the market log-volatility state.
pub const H_VAR: f64 = H_SIGMA * H_SIGMA / (1.0 - H_PHI * H_PHI);
/// Market gap scale in units of `σ_M,d`.
pub const GAP_SCALE: f64 = 0.45;

/// State of the market level carried from one day to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarketState {
    /// Yesterday's regime (`None` before the first generated day).
    pub regime: Option<RegimeState>,
    /// Yesterday's log-volatility state `h_{d−1}`.
    pub h: f64,
}

/// Script overrides at the market level for one day.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MarketOverride {
    /// Force the day's regime.
    pub regime: Option<RegimeState>,
    /// Force the market gap to this many `σ_M,d`.
    pub gap_sigmas: Option<f64>,
}

/// Everything the market level fixes for one day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarketDay {
    /// The day's regime.
    pub regime: RegimeState,
    /// Common daily volatility shock `ξ_d` (half of each symbol's innovation).
    pub xi: f64,
    /// Log-volatility state `h_d`.
    pub h: f64,
    /// Daily market factor σ `σ_M,d` (fraction).
    pub sigma: f64,
    /// Market factor drift per regular minute, `μ_M / (252·390)` (log return).
    pub drift_per_min: f64,
    /// Loading multiplier `c_M`.
    pub loading: f64,
    /// The factor's day type.
    pub day_type: PatternKind,
    /// The factor's drift profile, in units of `σ_M,d`.
    pub profile: Profile,
    /// Market overnight gap `gap_M,d` (log return).
    pub gap: f64,
    /// Multiplier on every directional term of the day (`MarketConfig::drift_scale`; 1 from
    /// [`draw_day`]). The symbols' skeletons and paths read it from here.
    pub drift_scale: f64,
}

impl MarketDay {
    /// The day with its directional terms multiplied by `s` (ADR 017): the factor drift per minute
    /// and the factor's drift profile. The gap is left alone: unscripted it is symmetric noise, and
    /// the `stress_gap` script's forced gap is a scripted shock. `s = 1` changes no bit.
    #[must_use]
    pub fn with_drift_scale(mut self, s: f64) -> Self {
        self.drift_scale = s;
        self.drift_per_min *= s;
        self.profile = self.profile.scaled(s);
        self
    }
}

/// Static inputs of the regime chain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chain {
    /// Transition matrix after `regime_speed`.
    pub matrix: [[f64; 4]; 4],
    /// Its stationary distribution.
    pub stationary: [f64; 4],
    /// Regime of the first generated day, if fixed.
    pub initial: Option<RegimeState>,
}

impl Chain {
    /// The chain for a `regime_speed` and optional initial regime.
    pub fn new(speed: f64, initial: Option<RegimeState>) -> Self {
        let matrix = regime::transition(speed);
        Self {
            matrix,
            stationary: regime::stationary(&matrix),
            initial,
        }
    }

    /// Next regime from `prev` with the uniform draw `u`.
    pub fn step(&self, prev: Option<RegimeState>, u: f64) -> RegimeState {
        let row = match prev {
            Some(r) => self.matrix[regime::index(r)],
            None => match self.initial {
                Some(r) => return r,
                None => self.stationary,
            },
        };
        let mut x = u;
        for (i, p) in row.iter().enumerate() {
            if x < *p {
                return RegimeState::ALL[i];
            }
            x -= p;
        }
        RegimeState::ALL[row.iter().rposition(|p| *p > 0.0).unwrap_or(0)]
    }
}

/// Draws the market level of the day with stream key `day_key`.
pub fn draw_day(seed: u64, day_key: u64, chain: &Chain, prev: MarketState, ov: MarketOverride) -> MarketDay {
    let mut d = Draw::new(seed, Stream::Regime, day_key, 0);
    let u = d.unit();
    let regime = ov.regime.unwrap_or_else(|| chain.step(prev.regime, u));
    let p = regime::params(regime);
    let xi = d.normal();
    let h = H_PHI * prev.h + H_SIGMA * xi;
    let sigma = p.vol / 252f64.sqrt() * (h - 0.5 * H_VAR).exp();
    let w = day_type::tilt(
        day_type::episode_weights(PatternKind::Neutral),
        p.up_tilt,
        p.down_tilt,
        p.range_tilt,
    );
    let day_type = day_type::COLUMNS[d.pick(&w)];
    let profile = profile::draw(day_type, &mut d, false);
    let z = d.normal();
    let gap = match ov.gap_sigmas {
        Some(k) => k * sigma,
        None => GAP_SCALE * sigma * z,
    };
    MarketDay {
        regime,
        xi,
        h,
        sigma,
        drift_per_min: p.drift / (252.0 * 390.0),
        loading: p.loading,
        day_type,
        profile,
        gap,
        drift_scale: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_frequencies_match_stationary() {
        let chain = Chain::new(1.0, None);
        let mut prev = None;
        let mut counts = [0u32; 4];
        let n = 5_000;
        for day in 0..n {
            let u = Draw::new(11, Stream::Regime, day, 0).unit();
            let r = chain.step(prev, u);
            counts[regime::index(r)] += 1;
            prev = Some(r);
        }
        for i in 0..4 {
            let share = f64::from(counts[i]) / n as f64;
            assert!(
                (share - chain.stationary[i]).abs() < 0.08,
                "{i}: {share} vs {}",
                chain.stationary[i]
            );
        }
    }

    #[test]
    fn overrides_apply() {
        let chain = Chain::new(1.0, Some(RegimeState::Bear));
        let st = MarketState { regime: None, h: 0.0 };
        let d = draw_day(1, 5, &chain, st, MarketOverride::default());
        assert_eq!(d.regime, RegimeState::Bear);
        let ov = MarketOverride {
            regime: Some(RegimeState::Stress),
            gap_sigmas: Some(-4.0),
        };
        let s = draw_day(1, 5, &chain, st, ov);
        assert_eq!(s.regime, RegimeState::Stress);
        assert!((s.gap + 4.0 * s.sigma).abs() < 1e-15);
        assert!(s.sigma > d.sigma);
        assert_eq!(draw_day(1, 5, &chain, st, ov), s);
    }
}
