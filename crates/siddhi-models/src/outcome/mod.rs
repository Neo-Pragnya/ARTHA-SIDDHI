//! Outcome of a plan (docs/07 §6): the closed-form barrier probability, the path simulation and the estimate.

mod analytic;
mod conditional;
mod sim;
mod student_t;

pub use analytic::{barrier_prob_analytic, outcome_analytic};
pub use conditional::{EntryKind, EntryStage, MIN_ENTERED_PATHS, allocate_pairs};
pub use sim::simulate_outcome;

use crate::error::ModelError;
use crate::stream::RngKey;
use crate::vol::SESSION_MINUTES;
use artha_core::inference::{OutcomeEstimate, OutcomeMethod, Prob};
use artha_core::plan::Side;

/// Shock distribution of the simulated paths.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shocks {
    /// Unit-variance Student-t with these degrees of freedom (> 2).
    StudentT(f64),
    /// Standard normal (used by the closed-form oracle test).
    Gaussian,
}

/// Per-minute volatility of the remaining path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VolInput<'a> {
    /// `σ²_s = σ²_day,post · û_s` for each future minute `s` (docs/07 §6.2).
    Seasonal {
        /// Posterior session variance `σ²_day,post` (log-return units).
        sigma2_day: f64,
        /// Seasonal profile `û`, length 390.
        seasonal: &'a [f64],
    },
    /// The same standard deviation every minute (log-return units per minute).
    Constant {
        /// Per-minute standard deviation.
        sigma_min: f64,
    },
}

/// Per-minute drift of the remaining path (in the direction of rising price).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DriftInput<'a> {
    /// No drift.
    Zero,
    /// The day-type posterior-mean drift path (`DayTypePosterior.drift_path`): one value per remaining five-minute
    /// step in units of `σ_day`, starting with the step that contains minute `as_of + 1`. Each step is spread evenly
    /// over its five minutes, shrunk by `shrink` (η) and capped so that `|Σμ_s| ≤ cap·√Σσ²_s`.
    Posterior {
        /// Drift per remaining five-minute step, units of `σ_day`.
        path_5m: &'a [f64],
        /// The session-open `σ_day` that scales the path (log-return units).
        sigma_day: f64,
        /// Shrinkage η (0.5).
        shrink: f64,
        /// Cap in units of the horizon's standard deviation (0.75).
        cap: f64,
    },
    /// The same drift every minute (log-return units per minute), uncapped.
    Constant {
        /// Per-minute drift.
        mu_min: f64,
    },
}

/// Everything the outcome estimate needs about one plan at one time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutcomeRequest<'a> {
    /// Direction of the plan.
    pub side: Side,
    /// Entry price `E`.
    pub entry: f64,
    /// Stop price `S` (below `E` for a long, above for a short).
    pub stop: f64,
    /// First target `G` (above `E` for a long, below for a short).
    pub target: f64,
    /// Horizon `H` in minutes (already the earlier of the plan horizon and its time stop).
    pub horizon_min: u32,
    /// Minutes of the session completed at `as_of` (0..=390); paths start at minute `minute + 1`.
    pub minute: u16,
    /// Volatility of the path.
    pub vol: VolInput<'a>,
    /// Drift of the path.
    pub drift: DriftInput<'a>,
    /// Shock distribution.
    pub shocks: Shocks,
    /// Antithetic pairs (2,048 by default; 4,096 paths).
    pub pairs: u32,
    /// Stop slippage in R (the cost model's stop slippage divided by `|E − S|`).
    pub stop_slip_r: f64,
    /// The entry stage of the `conditional` entry model (docs/07 §6.2); `None` for `immediate`, where every path
    /// starts at the entry price at `as_of`.
    pub entry_stage: Option<EntryStage<'a>>,
}

impl OutcomeRequest<'_> {
    /// Checks prices, horizon and inputs.
    pub fn validate(&self) -> Result<(), ModelError> {
        let bad = |m: &str| Err(ModelError::InvalidInput(m.to_owned()));
        let positive = |x: f64| x.is_finite() && x > 0.0;
        if !(positive(self.entry) && positive(self.stop) && positive(self.target)) {
            return bad("prices must be positive and finite");
        }
        let ordered = match self.side {
            Side::Long => self.stop < self.entry && self.entry < self.target,
            Side::Short => self.target < self.entry && self.entry < self.stop,
        };
        if !ordered {
            return bad("stop, entry and target are not in order for the side");
        }
        if self.pairs == 0 {
            return bad("pairs must be positive");
        }
        if let Shocks::StudentT(nu) = self.shocks
            && !(nu > 2.0 && nu.is_finite())
        {
            return bad("Student-t degrees of freedom must exceed 2");
        }
        if let VolInput::Seasonal { seasonal, sigma2_day } = self.vol
            && (seasonal.len() < SESSION_MINUTES || sigma2_day.is_nan() || sigma2_day < 0.0)
        {
            return bad("seasonal profile must have 390 minutes and variance must be non-negative");
        }
        if !self.stop_slip_r.is_finite() || self.stop_slip_r < 0.0 {
            return bad("stop slippage must be non-negative");
        }
        if let Some(e) = &self.entry_stage
            && !positive(e.last_px)
        {
            return bad("the last price of the entry stage must be positive and finite");
        }
        Ok(())
    }

    /// Steps simulated: `min(H, 390 − minute)` (the path ends at the regular close).
    pub fn steps(&self) -> usize {
        (self.horizon_min as usize).min(SESSION_MINUTES.saturating_sub(usize::from(self.minute)))
    }

    /// `(a, b, risk)`: log distances to target and stop in the favourable direction, and `|E − S|`.
    pub fn barriers(&self) -> (f64, f64, f64) {
        let (e, s, g) = (self.entry, self.stop, self.target);
        match self.side {
            Side::Long => ((g / e).ln(), (e / s).ln(), e - s),
            Side::Short => ((e / g).ln(), (s / e).ln(), s - e),
        }
    }

    /// R of a target hit, `|G − E| / |E − S|`.
    pub fn r_target(&self) -> f64 {
        (self.target - self.entry).abs() / (self.entry - self.stop).abs()
    }

    /// R of a stop, `−1 − slip`.
    pub fn r_stop(&self) -> f64 {
        -1.0 - self.stop_slip_r
    }

    /// Per-minute `(σ_s, μ_s)` in favourable log coordinates for the simulated steps, and `(Σμ_s, √Σσ²_s)`.
    pub fn minute_paths(&self) -> (Vec<f64>, Vec<f64>, f64, f64) {
        let var = self.minute_var();
        let var_sum: f64 = var.iter().sum();
        let mu = self.minute_drift(None, var_sum);
        let sigma: Vec<f64> = var.iter().map(|v| v.sqrt()).collect();
        let drift_used = mu.iter().sum();
        (sigma, mu, drift_used, var_sum.sqrt())
    }

    /// Per-minute variance `σ²_s` of the simulated steps (log-return units).
    pub(crate) fn minute_var(&self) -> Vec<f64> {
        let n = self.steps();
        let t0 = usize::from(self.minute);
        match self.vol {
            VolInput::Seasonal { sigma2_day, seasonal } => {
                (0..n).map(|i| sigma2_day * seasonal[t0 + i].max(0.0)).collect()
            }
            VolInput::Constant { sigma_min } => vec![sigma_min * sigma_min; n],
        }
    }

    /// Per-minute drift `μ_s` in favourable log coordinates for the simulated steps. With `path`, a
    /// `Posterior` drift input uses that five-minute path (one day type's) in place of its own, with the same
    /// scale, shrinkage and cap (the cap against `var_sum = Σσ²_s`); other drift inputs ignore `path`.
    pub(crate) fn minute_drift(&self, path: Option<&[f64]>, var_sum: f64) -> Vec<f64> {
        let n = self.steps();
        let t0 = usize::from(self.minute);
        let mut mu: Vec<f64> = match self.drift {
            DriftInput::Zero => vec![0.0; n],
            DriftInput::Constant { mu_min } => vec![mu_min; n],
            DriftInput::Posterior {
                path_5m,
                sigma_day,
                shrink,
                ..
            } => {
                let path_5m = path.unwrap_or(path_5m);
                let done_bars = t0 / 5;
                (0..n)
                    .map(|i| {
                        let step = (t0 + i) / 5; // minute t0+i+1 lies in 5-minute step (t0+i)/5
                        let v = path_5m.get(step - done_bars).copied().unwrap_or(0.0);
                        shrink * sigma_day * v / 5.0
                    })
                    .collect()
            }
        };
        if let DriftInput::Posterior { cap, .. } = self.drift {
            let total: f64 = mu.iter().sum();
            let lim = cap * var_sum.sqrt();
            if total.abs() > lim && total != 0.0 {
                let f = lim / total.abs();
                for m in &mut mu {
                    *m *= f;
                }
            }
        }
        if self.side == Side::Short {
            for m in &mut mu {
                *m = -*m;
            }
        }
        mu
    }
}

/// The raw result of an outcome estimate, before calibration and costs.
#[derive(Debug, Clone, PartialEq)]
pub struct RawOutcome {
    /// Horizon actually simulated (minutes).
    pub horizon_min: u32,
    /// Share of paths reaching the target first.
    pub p_target: f64,
    /// Share of paths reaching the stop first.
    pub p_stop: f64,
    /// Share of paths reaching neither.
    pub p_timeout: f64,
    /// Standard error of `p_target` (antithetic pairs as the sampling unit).
    pub se_target: f64,
    /// Mean R over paths.
    pub mean_r: f64,
    /// Mean R of timed-out paths (0 when none).
    pub mean_r_timeout: f64,
    /// Mean of R² over timed-out paths, R² (0 when none).
    pub mean_r2_timeout: f64,
    /// R quantiles at 5, 25, 50, 75, 95 %.
    pub r_quantiles: [f64; 5],
    /// Median adverse excursion in R.
    pub mae_r_q50: f64,
    /// 95th percentile adverse excursion in R.
    pub mae_r_q95: f64,
    /// R of a target hit.
    pub r_target: f64,
    /// R of a stop.
    pub r_stop: f64,
    /// Paths simulated (0 for analytic).
    pub n_paths: u32,
    /// `Σμ_s` in favourable log units.
    pub drift_used: f64,
    /// `√Σσ²_s` in log units.
    pub sigma_used: f64,
    /// Method.
    pub method: OutcomeMethod,
    /// Share of paths that entered (`conditional` entry model only; `None` for `immediate`).
    pub p_entry: Option<f64>,
    /// True when fewer than [`MIN_ENTERED_PATHS`] paths entered and the estimate fell back to `immediate`.
    pub low_entry_support: bool,
}

/// Expected gross R when the target probability is `p` and the difference to the raw probability is moved
/// to (or from) the stop outcome: `p·R_target + (p_stop + raw − p)·R_stop + p_timeout·mean R_timeout`.
pub fn expected_r(raw: &RawOutcome, p: f64) -> f64 {
    p * raw.r_target + (raw.p_stop + raw.p_target - p) * raw.r_stop + raw.p_timeout * raw.mean_r_timeout
}

/// Second moment of net R, `E[(R − c)²]` in R², when the target probability is `p` and the difference to the raw
/// probability is moved to (or from) the stop outcome, with cost `c` in R subtracted from every outcome:
/// `p·(R_target − c)² + (p_stop + raw − p)·(R_stop − c)² + p_timeout·E[(R_timeout − c)²]`.
pub fn second_moment_r(raw: &RawOutcome, p: f64, cost_r: f64) -> f64 {
    let sq = |x: f64| x * x;
    let timeout = raw.mean_r2_timeout - 2.0 * cost_r * raw.mean_r_timeout + cost_r * cost_r;
    p * sq(raw.r_target - cost_r)
        + (raw.p_stop + raw.p_target - p) * sq(raw.r_stop - cost_r)
        + raw.p_timeout * timeout.max(0.0)
}

/// The estimate by the configured method: simulation (`MonteCarlo`) or the closed form (`Analytic`).
pub fn estimate_outcome(
    req: &OutcomeRequest,
    method: OutcomeMethod,
    key: &RngKey,
) -> Result<RawOutcome, ModelError> {
    match method {
        OutcomeMethod::MonteCarlo => simulate_outcome(req, key),
        OutcomeMethod::Analytic => outcome_analytic(req),
    }
}

/// Builds the contract's `OutcomeEstimate` from a raw outcome, the calibrated `p_target` and the estimated cost
/// per share (dollars). `exp_r_gross` uses `p_target.p`; `exp_r_net_lo` and `r2_net_lo` use `p_target.lo`
/// (docs/07 §6.2, docs/09 §4.1).
pub fn finish_estimate(
    raw: &RawOutcome,
    p_target: Prob,
    est_cost_per_share: f64,
    risk_per_share: f64,
) -> OutcomeEstimate {
    let cost_r = if risk_per_share > 0.0 {
        est_cost_per_share / risk_per_share
    } else {
        0.0
    };
    let gross = expected_r(raw, p_target.p);
    let gross_lo = expected_r(raw, p_target.lo);
    OutcomeEstimate {
        horizon_min: raw.horizon_min,
        p_target,
        p_stop: raw.p_stop,
        p_timeout: raw.p_timeout,
        exp_r_gross: gross,
        exp_r_net: gross - cost_r,
        exp_r_net_lo: gross_lo - cost_r,
        r2_net_lo: second_moment_r(raw, p_target.lo, cost_r),
        r_quantiles: raw.r_quantiles,
        mae_r_q50: raw.mae_r_q50,
        mae_r_q95: raw.mae_r_q95,
        method: raw.method,
        n_paths: raw.n_paths,
        drift_used: raw.drift_used,
        sigma_used: raw.sigma_used,
        p_entry: raw.p_entry,
    }
}

#[cfg(test)]
mod tests;
