//! The intraday seasonal variance profile `û_t` (docs/07 §2).

use std::collections::VecDeque;

/// Minutes in a regular session.
pub const SESSION_MINUTES: usize = 390;
/// Sessions averaged into the profile.
pub const SEASONAL_SESSIONS: usize = 20;
/// Sessions needed before the estimated profile replaces the prior.
pub const SEASONAL_MIN_SESSIONS: usize = 5;
/// Half-width of the centred smoothing window (15 minutes).
const SMOOTH_HALF: usize = 7;

/// The fixed prior profile `û_t ∝ 0.55 + 2.2·exp(−τ/0.06) + 0.9·exp(−(1−τ)/0.05)`, `τ = t/390`, summing to 1.
pub fn prior_seasonal() -> Vec<f64> {
    let raw: Vec<f64> = (1..=SESSION_MINUTES)
        .map(|t| {
            let tau = t as f64 / SESSION_MINUTES as f64;
            0.55 + 2.2 * (-tau / 0.06).exp() + 0.9 * (-(1.0 - tau) / 0.05).exp()
        })
        .collect();
    normalise(raw)
}

fn normalise(mut v: Vec<f64>) -> Vec<f64> {
    let s: f64 = v.iter().sum();
    if s > 0.0 {
        for x in &mut v {
            *x /= s;
        }
    }
    v
}

/// Centred moving mean over 15 minutes (truncated at the session edges).
fn smooth(v: &[f64]) -> Vec<f64> {
    let n = v.len();
    (0..n)
        .map(|i| {
            let lo = i.saturating_sub(SMOOTH_HALF);
            let hi = (i + SMOOTH_HALF).min(n - 1);
            v[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64
        })
        .collect()
}

/// Accumulates per-session variance shares and produces the profile.
#[derive(Debug, Clone)]
pub struct SeasonalEstimator {
    /// Sum of share vectors of the session in progress.
    cur: Vec<f64>,
    /// Symbols added to the session in progress.
    cur_n: u32,
    /// Cross-sectional mean share vector of each finished session, newest last.
    hist: VecDeque<Vec<f64>>,
    /// The profile in use.
    profile: Vec<f64>,
    /// `cum[t] = Σ_{s≤t} û_s`, `cum[0] = 0`.
    cum: Vec<f64>,
}

impl Default for SeasonalEstimator {
    fn default() -> Self {
        Self::new()
    }
}

impl SeasonalEstimator {
    /// Starts with the prior profile.
    pub fn new() -> Self {
        let profile = prior_seasonal();
        let cum = cumulative(&profile);
        Self {
            cur: vec![0.0; SESSION_MINUTES],
            cur_n: 0,
            hist: VecDeque::with_capacity(SEASONAL_SESSIONS + 1),
            profile,
            cum,
        }
    }

    /// Adds one symbol's squared one-minute returns for the session in progress (ignored unless 390 long and positive).
    pub fn add(&mut self, minute_sq_returns: &[f64]) {
        if minute_sq_returns.len() != SESSION_MINUTES {
            return;
        }
        let total: f64 = minute_sq_returns.iter().sum();
        if !(total > 0.0 && total.is_finite()) {
            return;
        }
        for (c, r) in self.cur.iter_mut().zip(minute_sq_returns) {
            *c += r / total;
        }
        self.cur_n += 1;
    }

    /// Closes the session in progress and recomputes the profile (prior until 5 sessions exist).
    pub fn roll(&mut self) {
        if self.cur_n > 0 {
            let n = f64::from(self.cur_n);
            let mean: Vec<f64> = self.cur.iter().map(|c| c / n).collect();
            self.hist.push_back(mean);
            while self.hist.len() > SEASONAL_SESSIONS {
                self.hist.pop_front();
            }
        }
        self.cur.iter_mut().for_each(|c| *c = 0.0);
        self.cur_n = 0;
        if self.hist.len() >= SEASONAL_MIN_SESSIONS {
            let k = self.hist.len() as f64;
            let mut avg = vec![0.0; SESSION_MINUTES];
            for h in &self.hist {
                for (a, x) in avg.iter_mut().zip(h) {
                    *a += x / k;
                }
            }
            self.profile = normalise(smooth(&avg));
            self.cum = cumulative(&self.profile);
        }
    }

    /// The profile `û`, length 390, summing to 1.
    pub fn profile(&self) -> &[f64] {
        &self.profile
    }

    /// `U_t`, the share of session variance in minutes `1..=t` (`t` clamped to 390).
    pub fn cum_share(&self, t: u16) -> f64 {
        self.cum[usize::from(t).min(SESSION_MINUTES)]
    }

    /// Sessions in the estimate.
    pub fn sessions(&self) -> usize {
        self.hist.len()
    }
}

fn cumulative(p: &[f64]) -> Vec<f64> {
    let mut cum = Vec::with_capacity(p.len() + 1);
    let mut s = 0.0;
    cum.push(0.0);
    for x in p {
        s += x;
        cum.push(s);
    }
    cum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prior_sums_to_one_and_is_u_shaped() {
        let p = prior_seasonal();
        assert_eq!(p.len(), 390);
        assert!((p.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert!(p[0] > p[195] && p[389] > p[195]);
    }

    #[test]
    fn estimate_replaces_prior_after_five_sessions() {
        let mut s = SeasonalEstimator::new();
        let flat = vec![1e-6; 390];
        for k in 0..5 {
            assert_eq!(s.profile(), prior_seasonal().as_slice(), "session {k}");
            s.add(&flat);
            s.add(&flat);
            s.roll();
        }
        assert_eq!(s.sessions(), 5);
        for x in s.profile() {
            assert!((x - 1.0 / 390.0).abs() < 1e-12);
        }
        assert!((s.cum_share(390) - 1.0).abs() < 1e-12);
        assert_eq!(s.cum_share(0), 0.0);
    }

    #[test]
    fn keeps_twenty_sessions_and_ignores_bad_input() {
        let mut s = SeasonalEstimator::new();
        s.add(&[1.0; 10]);
        s.add(&[0.0; 390]);
        s.roll();
        assert_eq!(s.sessions(), 0);
        for _ in 0..25 {
            s.add(&[1.0; 390]);
            s.roll();
        }
        assert_eq!(s.sessions(), 20);
    }
}
