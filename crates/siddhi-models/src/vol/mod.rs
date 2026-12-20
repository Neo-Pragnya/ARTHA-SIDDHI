//! Volatility forecast (docs/07 §2): EWMA, pooled log HAR, seasonal profile and the intraday pace update.

mod har;
mod seasonal;

pub use har::{HAR_LAGS, HAR_RIDGE, HarFit, fit_har};
pub use seasonal::{SESSION_MINUTES, SeasonalEstimator, prior_seasonal};

use artha_core::config::siddhi::SiddhiConfig;
use artha_core::ids::SymbolId;
use artha_core::inference::{VolForecast, VolMethod};
use std::collections::VecDeque;

/// Returns used to seed the EWMA variance.
pub const EWMA_SEED: usize = 20;
/// Sessions kept per symbol for the HAR window and the open-to-close share.
pub const VOL_WINDOW: usize = 250;
/// HAR rows a symbol needs before HAR enters its forecast.
pub const HAR_MIN_SYMBOL_ROWS: usize = 30;
/// Pooled HAR rows needed before HAR enters any forecast.
pub const HAR_MIN_POOLED_ROWS: usize = 2000;
/// Clamp on `pace` before the intraday update (a numerical guard: zero or huge early `RV_sofar`).
pub const PACE_CLAMP: (f64, f64) = (0.1, 10.0);
/// Trading days per year, for annualising.
const YEAR: f64 = 252.0;

/// `pace = RV_sofar / (σ²_day·U_t)`; 1.0 when the denominator is not positive.
pub fn pace(rv_sofar: f64, sigma2_day: f64, cum_share: f64) -> f64 {
    let den = sigma2_day * cum_share;
    if den > 0.0 && rv_sofar.is_finite() {
        rv_sofar / den
    } else {
        1.0
    }
}

#[derive(Debug, Clone, Default)]
struct SymState {
    seed_buf: Vec<f64>,
    ewma: Option<f64>,
    /// `(r², RV)` of recent sessions, for `ρ_oc`.
    oc: VecDeque<(f64, f64)>,
    ln_rv: VecDeque<f64>,
}

impl SymState {
    fn rho_oc(&self) -> f64 {
        let (s_r2, s_rv) = self
            .oc
            .iter()
            .fold((0.0, 0.0), |(a, b), (r2, rv)| (a + r2, b + rv));
        if s_r2 > 0.0 {
            (s_rv / s_r2).clamp(0.5, 1.0)
        } else {
            1.0
        }
    }
}

/// Per-universe volatility state: EWMA per symbol, HAR coefficients, seasonal profile.
#[derive(Debug, Clone)]
pub struct VolModel {
    lambda: f64,
    har_weight: f64,
    refit_every: u32,
    tau0: f64,
    syms: Vec<SymState>,
    har: Option<HarFit>,
    last_fit: Option<u32>,
    seasonal: SeasonalEstimator,
}

impl VolModel {
    /// An empty model for `n_symbols` symbols (indexed by `SymbolId`).
    pub fn new(cfg: &SiddhiConfig, n_symbols: usize) -> Self {
        Self {
            lambda: cfg.ewma_lambda,
            har_weight: cfg.har_weight,
            refit_every: cfg.har_refit_every.max(1),
            tau0: cfg.pace_tau0,
            syms: vec![SymState::default(); n_symbols],
            har: None,
            last_fit: None,
            seasonal: SeasonalEstimator::new(),
        }
    }

    /// Replays history session by session, as live: per symbol, daily close-to-close returns, daily RV and
    /// per-session squared one-minute returns (each oldest first, aligned at the most recent session; shorter
    /// histories start later). Calls the scheduled open after every session.
    pub fn warm_up(
        &mut self,
        daily_returns: &[Vec<f64>],
        daily_rv: &[Vec<f64>],
        minute_sq_returns: &[Vec<Vec<f64>>],
    ) {
        let n = daily_returns.len().min(self.syms.len());
        let days = daily_returns.iter().map(Vec::len).max().unwrap_or(0);
        for d in 0..days {
            for (i, rets) in daily_returns.iter().enumerate().take(n) {
                let off = days - rets.len();
                if d < off {
                    continue;
                }
                let k = d - off;
                let rv = daily_rv
                    .get(i)
                    .and_then(|v| v.get(d.checked_sub(days.checked_sub(v.len())?)?).copied())
                    .unwrap_or(f64::NAN);
                let mins: &[f64] = minute_sq_returns
                    .get(i)
                    .and_then(|m| {
                        let moff = days.checked_sub(m.len())?;
                        m.get(d.checked_sub(moff)?).map(Vec::as_slice)
                    })
                    .unwrap_or(&[]);
                self.on_session_close(SymbolId(i as u32), rets[k], rv, mins);
            }
            self.on_session_open(d as u32 + 1);
        }
    }

    /// Scheduled work at a session open: roll the seasonal profile; refit HAR every `har_refit_every` sessions.
    pub fn on_session_open(&mut self, sessions_done: u32) {
        self.seasonal.roll();
        let due = self
            .last_fit
            .is_none_or(|l| sessions_done >= l + self.refit_every);
        if due {
            let series: Vec<Vec<f64>> = self
                .syms
                .iter()
                .map(|s| s.ln_rv.iter().copied().collect())
                .collect();
            let refs: Vec<&[f64]> = series.iter().map(Vec::as_slice).collect();
            if let Some(fit) = fit_har(&refs) {
                self.har = Some(fit);
                self.last_fit = Some(sessions_done);
            }
        }
    }

    /// Session close for one symbol: close-to-close log return, session RV, and its 390 squared minute returns
    /// (pass an empty slice when not available). Non-finite inputs are skipped.
    pub fn on_session_close(&mut self, sym: SymbolId, ret_cc: f64, rv: f64, minute_sq_returns: &[f64]) {
        let lambda = self.lambda;
        let Some(s) = self.syms.get_mut(sym.index()) else {
            return;
        };
        if ret_cc.is_finite() {
            let r2 = ret_cc * ret_cc;
            if let Some(v) = s.ewma {
                s.ewma = Some(lambda * v + (1.0 - lambda) * r2);
            } else {
                s.seed_buf.push(ret_cc);
                if s.seed_buf.len() >= EWMA_SEED {
                    let n = s.seed_buf.len() as f64;
                    let m = s.seed_buf.iter().sum::<f64>() / n;
                    let var = s.seed_buf.iter().map(|r| (r - m).powi(2)).sum::<f64>() / (n - 1.0);
                    s.ewma = Some(var);
                    s.seed_buf.clear();
                }
            }
            if rv.is_finite() && rv >= 0.0 {
                s.oc.push_back((r2, rv));
                if s.oc.len() > VOL_WINDOW {
                    s.oc.pop_front();
                }
            }
        }
        if rv.is_finite() && rv > 0.0 {
            s.ln_rv.push_back(rv.ln());
            if s.ln_rv.len() > VOL_WINDOW {
                s.ln_rv.pop_front();
            }
        }
        if s.ewma.is_some() {
            self.seasonal.add(minute_sq_returns);
        }
    }

    /// Session variance forecast with its parts: `(σ²_day, ewma annualised, har annualised, method)`.
    fn day_variance(&self, sym: SymbolId) -> Option<(f64, Option<f64>, Option<f64>, VolMethod)> {
        let s = self.syms.get(sym.index())?;
        let ewma_sess = s.ewma? * s.rho_oc();
        let ln: Vec<f64> = s.ln_rv.iter().copied().collect();
        let har_rv = self.har.as_ref().and_then(|h| h.forecast_rv(&ln));
        let eligible = self.har.as_ref().is_some_and(|h| {
            h.rows >= HAR_MIN_POOLED_ROWS
                && h.rows_per_series.get(sym.index()).copied().unwrap_or(0) >= HAR_MIN_SYMBOL_ROWS
        });
        let w = match har_rv {
            Some(_) if eligible => self.har_weight.clamp(0.0, 1.0),
            _ => 0.0,
        };
        let har_v = har_rv.unwrap_or(0.0);
        let var = w * har_v + (1.0 - w) * ewma_sess;
        let method = if w <= 0.0 {
            VolMethod::Ewma
        } else if w >= 1.0 {
            VolMethod::Har
        } else {
            VolMethod::Blend
        };
        Some((
            var,
            Some((ewma_sess * YEAR).sqrt()),
            har_rv.map(|v| (v * YEAR).sqrt()),
            method,
        ))
    }

    /// `σ_day` at the open (standard deviation of today's open-to-close log return); `None` until 20 returns exist.
    pub fn forecast_open(&self, sym: SymbolId) -> Option<f64> {
        self.day_variance(sym).map(|(v, ..)| v.sqrt())
    }

    /// The forecast after `minute` minutes of the session (0..=390) given today's realised variance so far.
    pub fn forecast(&self, sym: SymbolId, minute: u16, rv_sofar: f64) -> Option<VolForecast> {
        let (var, ewma, har, method) = self.day_variance(sym)?;
        let t = minute.min(SESSION_MINUTES as u16);
        let tau = f64::from(t) / SESSION_MINUTES as f64;
        let u = self.seasonal.cum_share(t);
        let kappa = tau / (tau + self.tau0);
        let p = pace(rv_sofar, var, u).clamp(PACE_CLAMP.0, PACE_CLAMP.1);
        let post = if t == 0 { var } else { var * p.powf(kappa) };
        let rem = post * (1.0 - u).max(0.0);
        let next = self
            .seasonal
            .profile()
            .get(usize::from(t))
            .copied()
            .unwrap_or(0.0);
        Some(VolForecast {
            sigma_day: post.sqrt(),
            sigma_rem: rem.sqrt(),
            sigma_min: (post * next).sqrt(),
            ewma,
            har,
            method,
        })
    }

    /// The seasonal profile `û`, length 390, summing to 1.
    pub fn seasonal(&self) -> &[f64] {
        self.seasonal.profile()
    }

    /// `U_t`, the share of session variance in the first `minute` minutes.
    pub fn cum_share(&self, minute: u16) -> f64 {
        self.seasonal.cum_share(minute)
    }

    /// The current HAR fit, if any.
    pub fn har_fit(&self) -> Option<&HarFit> {
        self.har.as_ref()
    }
}

#[cfg(test)]
mod tests;
