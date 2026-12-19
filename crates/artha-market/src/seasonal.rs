//! Intraday shapes of one session (docs/05 §5, §7): variance shares, volume shares and the quote
//! widening, per minute, for the pre-market and the regular session.
//!
//! ```text
//! w(τ)   = 0.55 + 2.2·exp(−τ/0.06) + 0.9·exp(−(1−τ)/0.05)        u_t = w(τ_t) / Σ_s w(τ_s)
//! w_v(τ) = 0.6  + 2.6·exp(−τ/0.05) + 1.6·exp(−(1−τ)/0.04)        v_t = w_v(τ_t) / Σ_s w_v(τ_s)
//! ```
//!
//! `τ_t = (t + ½)/N` is the midpoint of regular minute `t` of `N`. Pre-market minutes carry 15% of the
//! day's variance budget spread evenly and 3% of the day's volume, two thirds of it in the last 30
//! minutes.

/// Minutes of pre-market (07:00–09:30 ET).
pub const PREMARKET_MINUTES: usize = 150;
/// Pre-market share of the day's variance budget.
pub const PREMARKET_VARIANCE: f64 = 0.15;
/// Pre-market share of the day's volume.
pub const PREMARKET_VOLUME: f64 = 0.03;
/// Share of pre-market volume that falls in its last 30 minutes.
pub const PREMARKET_LATE_SHARE: f64 = 2.0 / 3.0;

/// Seasonal variance weight `w(τ)`.
pub fn var_weight(tau: f64) -> f64 {
    0.55 + 2.2 * (-tau / 0.06).exp() + 0.9 * (-(1.0 - tau) / 0.05).exp()
}

/// Seasonal volume weight `w_v(τ)`.
pub fn volume_weight(tau: f64) -> f64 {
    0.6 + 2.6 * (-tau / 0.05).exp() + 1.6 * (-(1.0 - tau) / 0.04).exp()
}

/// Per-minute shapes of one session; index 0 is the first generated minute (the first pre-market
/// minute when the pre-market is on, else the open).
#[derive(Debug, Clone, PartialEq)]
pub struct DayShape {
    /// Number of pre-market minutes generated (0 or 150).
    pub n_pre: usize,
    /// Number of regular-session minutes (390, or 210 on an early close).
    pub n_reg: usize,
    /// Variance share of each minute (regular shares sum to 1; pre-market adds 0.15).
    pub var_share: Vec<f64>,
    /// `√var_share`.
    pub sd_share: Vec<f64>,
    /// Volume share of each minute relative to the regular session's expected volume.
    pub vol_share: Vec<f64>,
    /// Session fraction at the end of each minute (0 throughout the pre-market).
    pub tau_end: Vec<f64>,
    /// Quote widening `1 + 1.5·exp(−τ/0.03)` with `τ` at the minute's close (τ = 0 in the pre-market).
    pub quote_widen: Vec<f64>,
}

impl DayShape {
    /// The shapes of a session with `n_reg` regular minutes, with or without the pre-market.
    pub fn new(n_reg: usize, premarket: bool) -> Self {
        let n_pre = if premarket { PREMARKET_MINUTES } else { 0 };
        let n = n_pre + n_reg;
        let nr = n_reg as f64;
        let mut var_share = Vec::with_capacity(n);
        let mut vol_share = Vec::with_capacity(n);
        let mut tau_end = Vec::with_capacity(n);
        let mut quote_widen = Vec::with_capacity(n);
        let late = 30.min(n_pre);
        for t in 0..n_pre {
            var_share.push(PREMARKET_VARIANCE / n_pre as f64);
            let share = if t >= n_pre - late {
                PREMARKET_LATE_SHARE / late as f64
            } else {
                (1.0 - PREMARKET_LATE_SHARE) / (n_pre - late) as f64
            };
            vol_share.push(PREMARKET_VOLUME * share);
            tau_end.push(0.0);
            quote_widen.push(2.5);
        }
        let mid = |t: usize| (t as f64 + 0.5) / nr;
        let wsum: f64 = (0..n_reg).map(|t| var_weight(mid(t))).sum();
        let vsum: f64 = (0..n_reg).map(|t| volume_weight(mid(t))).sum();
        for t in 0..n_reg {
            var_share.push(var_weight(mid(t)) / wsum);
            vol_share.push(volume_weight(mid(t)) / vsum);
            let te = (t as f64 + 1.0) / nr;
            tau_end.push(te);
            quote_widen.push(1.0 + 1.5 * (-te / 0.03).exp());
        }
        let sd_share = var_share.iter().map(|v| v.sqrt()).collect();
        Self {
            n_pre,
            n_reg,
            var_share,
            sd_share,
            vol_share,
            tau_end,
            quote_widen,
        }
    }

    /// Total number of generated minutes.
    pub fn len(&self) -> usize {
        self.n_pre + self.n_reg
    }

    /// True when no minute is generated (never for a real session).
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_sum() {
        let s = DayShape::new(390, true);
        assert_eq!(s.len(), 540);
        let reg: f64 = s.var_share[150..].iter().sum();
        let pre: f64 = s.var_share[..150].iter().sum();
        assert!((reg - 1.0).abs() < 1e-12 && (pre - 0.15).abs() < 1e-12);
        let vreg: f64 = s.vol_share[150..].iter().sum();
        let vpre: f64 = s.vol_share[..150].iter().sum();
        let vlate: f64 = s.vol_share[120..150].iter().sum();
        assert!((vreg - 1.0).abs() < 1e-12 && (vpre - 0.03).abs() < 1e-12);
        assert!((vlate - 0.02).abs() < 1e-12);
        assert!((s.tau_end[539] - 1.0).abs() < 1e-12);
        let early = DayShape::new(210, false);
        assert_eq!(early.len(), 210);
        assert!((early.var_share.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn open_is_more_volatile_than_midday() {
        let s = DayShape::new(390, false);
        let open: f64 = s.var_share[..30].iter().sum();
        let noon: f64 = s.var_share[150..180].iter().sum();
        let r = open / noon;
        assert!(r > 2.0 && r < 6.0, "ratio {r}");
    }
}
