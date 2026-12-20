//! Closed-form barrier probability for Brownian motion with drift (docs/07 §6.1).

use super::{OutcomeRequest, RawOutcome};
use crate::error::ModelError;
use artha_core::inference::OutcomeMethod;

/// Probability that log price, a Brownian motion with drift `mu` and standard deviation `sigma` per minute
/// started at 0, reaches `+a` before `−b` (no horizon). `a, b > 0` in log units.
///
/// `P = (1 − e^{2μb/σ²}) / (e^{−2μa/σ²} − e^{2μb/σ²})`, evaluated in an overflow-free form; the limit
/// `b/(a+b)` is used when `|μ|·(a+b)/σ² < 1e-8`.
pub fn barrier_prob_analytic(mu: f64, sigma: f64, a: f64, b: f64) -> f64 {
    let s2 = sigma * sigma;
    if s2 <= 0.0 {
        return if mu > 0.0 {
            1.0
        } else if mu < 0.0 {
            0.0
        } else {
            b / (a + b)
        };
    }
    if mu.abs() * (a + b) / s2 < 1e-8 {
        return b / (a + b);
    }
    let k = 2.0 * mu / s2;
    let p = if k > 0.0 {
        // (1 − e^{−kb}) / (1 − e^{−k(a+b)})
        (-k * b).exp_m1() / (-k * (a + b)).exp_m1()
    } else {
        // with c = −k > 0: e^{−ca}·(1 − e^{−cb}) / (1 − e^{−c(a+b)})
        let c = -k;
        (-c * a).exp() * (-c * b).exp_m1() / (-c * (a + b)).exp_m1()
    };
    p.clamp(0.0, 1.0)
}

/// The analytic outcome: per-minute drift and variance averaged over the horizon, no time limit, so
/// `p_timeout = 0` (unless the session has no minutes left). Adverse excursion is not estimated (reported as 0).
pub fn outcome_analytic(req: &OutcomeRequest) -> Result<RawOutcome, ModelError> {
    req.validate()?;
    let (a, b, _) = req.barriers();
    let n = req.steps();
    let (_, _, drift, sigma) = req.minute_paths();
    let (r_t, r_s) = (req.r_target(), req.r_stop());
    let (p, p_stop, p_timeout) = if n == 0 {
        (0.0, 0.0, 1.0)
    } else {
        let p = barrier_prob_analytic(drift / n as f64, sigma / (n as f64).sqrt(), a, b);
        (p, 1.0 - p, 0.0)
    };
    let q = |level: f64| {
        if p_timeout > 0.0 {
            0.0
        } else if level < p_stop {
            r_s
        } else {
            r_t
        }
    };
    Ok(RawOutcome {
        horizon_min: n as u32,
        p_target: p,
        p_stop,
        p_timeout,
        se_target: 0.0,
        mean_r: p * r_t + p_stop * r_s,
        mean_r_timeout: 0.0,
        mean_r2_timeout: 0.0,
        r_quantiles: [q(0.05), q(0.25), q(0.5), q(0.75), q(0.95)],
        mae_r_q50: 0.0,
        mae_r_q95: 0.0,
        r_target: r_t,
        r_stop: r_s,
        n_paths: 0,
        drift_used: drift,
        sigma_used: sigma,
        method: OutcomeMethod::Analytic,
        p_entry: None,
        low_entry_support: false,
    })
}
