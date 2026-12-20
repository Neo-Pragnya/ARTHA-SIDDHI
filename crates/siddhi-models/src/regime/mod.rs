//! Market regime (docs/07 §3): a four-state Gaussian HMM on the benchmark's `(r_d, ln RV_d)`, label mapping,
//! the Hamilton filter at each close, and the intraday nowcast.

mod hmm;
mod labels;

pub use hmm::{GaussianHmm, HmmFit, HmmPrior, prior_mean_transitions};
pub use labels::{LabelRule, StateParams, label_probs, membership, norm_cdf, top_label};

use artha_core::config::siddhi::SiddhiConfig;
use artha_core::inference::{MarketRegime, RegimeState};
use artha_core::time::Ts;
use std::collections::VecDeque;

/// States of the regime model.
pub const REGIME_STATES: usize = 4;
/// Sessions of history needed before the model fits and can be warm.
pub const REGIME_MIN_SESSIONS: usize = 120;
/// Session fraction before which the nowcast reports the one-step prediction only.
pub const NOWCAST_MIN_FRAC: f64 = 0.1;
/// Annualised volatility below which a rising state may be labelled Bull.
pub const BULL_MAX_VOL: f64 = 0.18;

/// The hard label of one fitted state from its parameters: the thresholds of docs/07 §3 without uncertainty
/// (the limit of [`membership`] as the state's standard errors go to zero). The model itself uses soft labels.
pub fn label_state(mu_r: f64, mu_v: f64, stress_vol: f64, drift_band: f64) -> RegimeState {
    let vol = (mu_v / 2.0).exp() * 252f64.sqrt();
    let drift = 252.0 * mu_r;
    if vol >= stress_vol {
        RegimeState::Stress
    } else if drift <= -drift_band {
        RegimeState::Bear
    } else if drift >= drift_band && vol < BULL_MAX_VOL {
        RegimeState::Bull
    } else {
        RegimeState::Chop
    }
}

/// The benchmark regime model: history window, fitted HMM, filter state.
#[derive(Debug, Clone)]
pub struct RegimeModel {
    version: u32,
    refit_every: u32,
    window: usize,
    rule: LabelRule,
    floor: f64,
    prior: HmmPrior,
    hist: VecDeque<(f64, f64)>,
    fit: Option<HmmFit>,
    /// Label membership `W[s]` of each fitted state (docs/07 §3), recomputed at each refit.
    membership: Vec<[f64; 4]>,
    labels: Vec<RegimeState>,
    ever_converged: bool,
    last_fit: Option<u32>,
    /// Filtered distribution over fitted states after the last close.
    alpha: Option<Vec<f64>>,
    last_as_of: Ts,
}

impl RegimeModel {
    /// An empty model.
    pub fn new(cfg: &SiddhiConfig) -> Self {
        Self {
            version: cfg.version,
            refit_every: cfg.regime_refit_every.max(1),
            window: (cfg.regime_window as usize).max(REGIME_MIN_SESSIONS),
            rule: LabelRule {
                stress_vol: cfg.regime_stress_vol,
                drift_band: cfg.regime_drift_band,
                vol_se: cfg.regime_label_vol_se,
            },
            floor: cfg.regime_prob_floor,
            prior: HmmPrior {
                sticky_alpha: cfg.regime_sticky_alpha,
                ..HmmPrior::default()
            },
            hist: VecDeque::new(),
            fit: None,
            membership: Vec::new(),
            labels: Vec::new(),
            ever_converged: false,
            last_fit: None,
            alpha: None,
            last_as_of: Ts::EPOCH,
        }
    }

    /// Loads history `(return, ln RV)` per session (oldest first), fits once and filters through it.
    pub fn warm_up(&mut self, history: &[(f64, f64)]) {
        for &(r, v) in history {
            self.push(r, v);
        }
        self.refit(history.len() as u32);
    }

    fn push(&mut self, r: f64, v: f64) -> bool {
        if !(r.is_finite() && v.is_finite()) {
            return false;
        }
        self.hist.push_back((r, v));
        while self.hist.len() > self.window {
            self.hist.pop_front();
        }
        true
    }

    /// Scheduled refit at a session open, every `regime_refit_every` sessions, warm-started from the last fit.
    pub fn on_session_open(&mut self, sessions_done: u32) {
        let due = self
            .last_fit
            .is_none_or(|l| sessions_done >= l + self.refit_every);
        if due {
            self.refit(sessions_done);
        }
    }

    fn refit(&mut self, sessions_done: u32) {
        if self.hist.len() < REGIME_MIN_SESSIONS {
            return;
        }
        let obs: Vec<(f64, f64)> = self.hist.iter().copied().collect();
        let init = self.fit.as_ref().map(|f| f.hmm.clone());
        let Some(fit) = GaussianHmm::fit(&obs, REGIME_STATES, init.as_ref(), &self.prior) else {
            return;
        };
        self.ever_converged |= fit.converged;
        self.membership = (0..REGIME_STATES)
            .map(|s| {
                let params = StateParams {
                    mu_r: fit.hmm.mu_r[s],
                    var_r: fit.hmm.var_r[s],
                    mu_v: fit.hmm.mu_v[s],
                    n: fit.occupancy.get(s).copied().unwrap_or(1.0),
                };
                membership(params, self.rule)
            })
            .collect();
        self.labels = self.membership.iter().map(top_label).collect();
        self.alpha = fit.hmm.filter(&obs).pop();
        self.fit = Some(fit);
        self.last_fit = Some(sessions_done);
    }

    /// Session close: append the observation, advance the filter, return the filtered regime.
    pub fn on_session_close(&mut self, ret: f64, ln_rv: f64, as_of: Ts) -> MarketRegime {
        self.last_as_of = as_of;
        if self.push(ret, ln_rv)
            && let Some(fit) = &self.fit
        {
            let h = &fit.hmm;
            let prior = self.alpha.as_ref().map_or_else(|| h.pi.clone(), |a| h.predict(a));
            let ll: Vec<f64> = (0..h.k()).map(|s| h.ln_emission(s, ret, ln_rv)).collect();
            self.alpha = Some(GaussianHmm::update(&prior, &ll));
        }
        self.regime_from(self.alpha.as_deref(), as_of)
    }

    /// The regime after the last close, without new data.
    pub fn current(&self) -> MarketRegime {
        self.regime_from(self.alpha.as_deref(), self.last_as_of)
    }

    /// Intraday nowcast at session fraction `frac` with today's return and realised variance so far and the
    /// seasonal cumulative share `cum_share = U_t`. Before `frac = 0.1` it is the one-step prediction.
    pub fn nowcast(
        &self,
        ret_sofar: f64,
        rv_sofar: f64,
        frac: f64,
        cum_share: f64,
        as_of: Ts,
    ) -> MarketRegime {
        let (Some(fit), Some(alpha)) = (&self.fit, &self.alpha) else {
            return self.regime_from(None, as_of);
        };
        let h = &fit.hmm;
        let pred = h.predict(alpha);
        if frac < NOWCAST_MIN_FRAC || !ret_sofar.is_finite() {
            return self.regime_from(Some(&pred), as_of);
        }
        let tau = frac.min(1.0);
        let v_proj = if rv_sofar > 0.0 && cum_share > 0.0 {
            Some((rv_sofar / cum_share).ln())
        } else {
            None
        };
        let ll: Vec<f64> = (0..h.k())
            .map(|s| {
                let mut l = ln_norm(ret_sofar, h.mu_r[s] * tau, h.var_r[s] * tau);
                if let Some(v) = v_proj {
                    l += ln_norm(v, h.mu_v[s], h.var_v[s] / tau);
                }
                l
            })
            .collect();
        let post = GaussianHmm::update(&pred, &ll);
        self.regime_from(Some(&post), as_of)
    }

    /// Label probabilities `Σ_s α_s·W[s]` mixed with the uniform floor (uniform without a fit).
    fn regime_from(&self, alpha: Option<&[f64]>, as_of: Ts) -> MarketRegime {
        let probs = match alpha {
            Some(a) if self.membership.len() == a.len() => label_probs(a, &self.membership, self.floor),
            _ => [0.25; 4],
        };
        let warm = self.is_warm();
        let state = if alpha.is_some() && warm {
            let mut best = 0;
            for i in 1..4 {
                if probs[i] > probs[best] {
                    best = i;
                }
            }
            RegimeState::ALL[best]
        } else {
            RegimeState::Chop
        };
        MarketRegime {
            as_of,
            probs,
            state,
            model_version: self.version,
            warm,
        }
    }

    /// True once 120 sessions exist and one fit has converged.
    pub fn is_warm(&self) -> bool {
        self.ever_converged && self.hist.len() >= REGIME_MIN_SESSIONS
    }

    /// The current fit, if any.
    pub fn fit(&self) -> Option<&HmmFit> {
        self.fit.as_ref()
    }

    /// Each fitted state's highest-membership label, for display (in `mu_v` order).
    pub fn labels(&self) -> &[RegimeState] {
        &self.labels
    }

    /// The label membership row `W[s]` of each fitted state, in `RegimeState::ALL` order (in `mu_v` order).
    pub fn membership(&self) -> &[[f64; 4]] {
        &self.membership
    }
}

fn ln_norm(x: f64, m: f64, v: f64) -> f64 {
    -0.5 * ((2.0 * std::f64::consts::PI * v).ln() + (x - m) * (x - m) / v)
}

#[cfg(test)]
mod tests;
