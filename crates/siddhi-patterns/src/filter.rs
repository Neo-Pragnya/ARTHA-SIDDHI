//! `DayTypeFilter`: running Girsanov log likelihood ratios and the tempered day-type posterior (docs/07 §4.1, §4.3).

use crate::templates::{BANK, DELTA, STEP_MINUTES, STEPS};
use artha_core::config::SiddhiConfig;
use artha_core::inference::{CalibrationStatus, DayTypePosterior, PatternKind, Prob, TemplateFit};
use artha_core::time::Ts;

/// Default template noise `ν` when a configured value is not usable.
pub const DEFAULT_NOISE: f64 = 0.85;
/// Default temperature `T` when a supplied value is not usable.
pub const DEFAULT_TEMPERATURE: f64 = 1.5;
/// Factor applied to `T` (down and up) for the interval (docs/07 §4.3).
pub const INTERVAL_T_FACTOR: f64 = 1.5;
/// Minimum half-width of a day-type interval.
pub const INTERVAL_MIN_HALF: f64 = 0.05;

/// One symbol's day-type filter: holds the running log likelihood ratio of every template against
/// "no drift" for the current session. Reset at the open, updated on each 5-minute close.
#[derive(Debug, Clone, PartialEq)]
pub struct DayTypeFilter {
    nu: f64,
    inv_nu2: f64,
    sigma_day: f64,
    open_px: f64,
    ready: bool,
    step: usize,
    x: f64,
    llr: Vec<f64>,
}

impl Default for DayTypeFilter {
    fn default() -> Self {
        Self::new(DEFAULT_NOISE)
    }
}

impl DayTypeFilter {
    /// A filter with template noise `nu` (`ν`, per session, in units of `sigma_day`); a non-positive or
    /// non-finite `nu` falls back to [`DEFAULT_NOISE`]. Not ready until [`DayTypeFilter::reset`].
    pub fn new(nu: f64) -> Self {
        let nu = if nu.is_finite() && nu > 0.0 {
            nu
        } else {
            DEFAULT_NOISE
        };
        Self {
            nu,
            inv_nu2: 1.0 / (nu * nu),
            sigma_day: f64::NAN,
            open_px: f64::NAN,
            ready: false,
            step: 0,
            x: 0.0,
            llr: vec![0.0; BANK.len()],
        }
    }

    /// A filter with `ν = cfg.day_noise`.
    pub fn from_config(cfg: &SiddhiConfig) -> Self {
        Self::new(cfg.day_noise)
    }

    /// Starts a session: `sigma_day_open` is the session-open forecast of the open-to-close log-return
    /// standard deviation (a fraction, fixed for the day) and `open_px` the regular-session open price.
    /// The filter accepts bars only when both are finite and positive.
    pub fn reset(&mut self, sigma_day_open: f64, open_px: f64) {
        self.sigma_day = sigma_day_open;
        self.open_px = open_px;
        self.ready =
            sigma_day_open.is_finite() && sigma_day_open > 0.0 && open_px.is_finite() && open_px > 0.0;
        self.step = 0;
        self.x = 0.0;
        self.llr.iter_mut().for_each(|l| *l = 0.0);
    }

    /// Feeds the close of a 5-minute bar; `minute` is minutes since the regular open at the bar's close
    /// (5 for the first bar, 390 for the last). Returns whether the bar was used.
    ///
    /// A bar is ignored when the filter is not ready, the close is not a positive finite price, or its
    /// step (`minute / 5`, capped at 78) is not after the last one used. A skipped step (missing bar)
    /// is handled exactly: the increment over `k` steps is scored with the drift the template expects
    /// over those `k` steps.
    pub fn on_bar_5m(&mut self, close: f64, minute: u16) -> bool {
        if !self.ready || !close.is_finite() || close <= 0.0 {
            return false;
        }
        let j = usize::from(minute / STEP_MINUTES).min(STEPS);
        if j <= self.step {
            return false;
        }
        let x_new = (close / self.open_px).ln() / self.sigma_day;
        let dx = x_new - self.x;
        let s = self.step;
        let bank = &BANK.templates;
        if j == s + 1 {
            for (l, t) in self.llr.iter_mut().zip(bank) {
                *l += self.inv_nu2 * (t.deriv[s] * dx - t.half_sq[s]);
            }
        } else {
            let scale = self.inv_nu2 / ((j - s) as f64 * DELTA);
            for (l, t) in self.llr.iter_mut().zip(bank) {
                let m = t.path[j] - t.path[s];
                *l += scale * (m * dx - 0.5 * m * m);
            }
        }
        self.step = j;
        self.x = x_new;
        true
    }

    /// A filter reset with `sigma_day_open` and `open_px` and fed `closes` as `(minute, close)` in order;
    /// identical to calling [`DayTypeFilter::on_bar_5m`] bar by bar.
    pub fn replay(nu: f64, sigma_day_open: f64, open_px: f64, closes: &[(u16, f64)]) -> Self {
        let mut f = Self::new(nu);
        f.reset(sigma_day_open, open_px);
        for &(minute, close) in closes {
            f.on_bar_5m(close, minute);
        }
        f
    }

    /// True after a reset with a usable `sigma_day` and open price.
    pub fn is_ready(&self) -> bool {
        self.ready
    }

    /// Grid steps consumed so far (0 at the open, 78 at the close).
    pub fn step(&self) -> usize {
        self.step
    }

    /// Template noise `ν` in use.
    pub fn noise(&self) -> f64 {
        self.nu
    }

    /// Current normalised path value `x = ln(close/open) / sigma_day`.
    pub fn x(&self) -> f64 {
        self.x
    }

    /// Running log likelihood ratio of every template against no drift, in `TemplateBank` order.
    pub fn llrs(&self) -> &[f64] {
        &self.llr
    }

    /// Class probabilities in `PatternKind::INTRADAY` order at temperature `temperature`, without
    /// intervals or drift path (cheap; for fitting the temperature).
    pub fn class_probs(&self, prior: &[f64; 5], temperature: f64) -> [f64; 5] {
        let t = usable_temperature(temperature);
        let ln_prior = ln_prior(prior);
        let (_, post) = self.class_posterior(&ln_prior, t);
        post
    }

    /// The tempered posterior over the five day types at `as_of`: probabilities with intervals
    /// (status `Uncalibrated`, `n = 0`; the caller sets them once the temperature is fitted), the best
    /// template of each class, and the posterior-mean drift for each remaining 5-minute step in units of
    /// `sigma_day` per step (its sum is the expected remaining normalised move).
    ///
    /// `prior` need not be normalised; non-finite or negative entries count as zero, and an all-zero
    /// prior is uniform. A non-positive or non-finite `temperature` falls back to [`DEFAULT_TEMPERATURE`].
    pub fn posterior(&self, prior: &[f64; 5], temperature: f64, as_of: Ts) -> DayTypePosterior {
        let t = usable_temperature(temperature);
        let ln_prior = ln_prior(prior);
        let (class_lse, post) = self.class_posterior(&ln_prior, t);
        let (_, lo_t) = self.class_posterior(&ln_prior, t / INTERVAL_T_FACTOR);
        let (_, hi_t) = self.class_posterior(&ln_prior, t * INTERVAL_T_FACTOR);

        let probs: [Prob; 5] = std::array::from_fn(|k| {
            let p = post[k];
            let lo = p.min(lo_t[k]).min(hi_t[k]).min(p - INTERVAL_MIN_HALF).max(0.0);
            let hi = p.max(lo_t[k]).max(hi_t[k]).max(p + INTERVAL_MIN_HALF).min(1.0);
            Prob {
                p,
                raw: p,
                lo,
                hi,
                status: CalibrationStatus::Uncalibrated,
                n: 0,
            }
        });

        let best = self.best_templates();

        // Template weights: class posterior times the within-class tempered share. Each class's own drift path
        // (the within-class share alone) is kept beside it for the entry-conditional outcome (docs/07 §6.2).
        let mut drift_path = vec![0.0; STEPS - self.step];
        let mut type_drift_paths: Vec<Vec<f64>> = vec![Vec::new(); BANK.ranges.len()];
        for (k, range) in BANK.ranges.iter().enumerate() {
            if post[k] <= 0.0 {
                continue;
            }
            let mut own = vec![0.0; STEPS - self.step];
            for i in range.clone() {
                let share = (self.llr[i] / t - class_lse[k]).exp();
                let w = post[k] * share;
                if w == 0.0 {
                    continue;
                }
                let path = &BANK.templates[i].path;
                for ((d, o), j) in drift_path.iter_mut().zip(own.iter_mut()).zip(self.step..STEPS) {
                    let step = path[j + 1] - path[j];
                    *d += w * step;
                    *o += share * step;
                }
            }
            type_drift_paths[k] = own;
        }

        DayTypePosterior {
            as_of,
            probs,
            best,
            drift_path,
            type_drift_paths,
            temperature: t,
        }
    }

    /// The highest-likelihood template of each class, in `PatternKind::INTRADAY` order (first wins ties).
    pub fn best_templates(&self) -> Vec<TemplateFit> {
        BANK.ranges
            .iter()
            .map(|range| {
                let mut bi = range.start;
                for i in range.clone() {
                    if self.llr[i] > self.llr[bi] {
                        bi = i;
                    }
                }
                BANK.templates[bi].fit(self.llr[bi])
            })
            .collect()
    }

    /// Per class: the log-sum-exp of `llr/T` over its templates, and the normalised posterior.
    fn class_posterior(&self, ln_prior: &[f64; 5], t: f64) -> ([f64; 5], [f64; 5]) {
        let mut lse = [0.0; 5];
        let mut ln_post = [f64::NEG_INFINITY; 5];
        for (k, range) in BANK.ranges.iter().enumerate() {
            lse[k] = log_sum_exp(self.llr[range.clone()].iter().map(|l| l / t));
            // ln L_k = lse_k − ln n_k
            ln_post[k] = ln_prior[k] + lse[k] - (range.len() as f64).ln();
        }
        let z = log_sum_exp(ln_post.iter().copied());
        if !z.is_finite() {
            return (lse, [0.2; 5]);
        }
        let mut post = ln_post.map(|l| (l - z).exp());
        let s: f64 = post.iter().sum();
        for p in &mut post {
            *p /= s;
        }
        (lse, post)
    }
}

/// `ln Σ exp(v)`, computed stably; `−∞` for an empty or all-`−∞` input.
pub fn log_sum_exp(values: impl Iterator<Item = f64> + Clone) -> f64 {
    let m = values.clone().fold(f64::NEG_INFINITY, f64::max);
    if !m.is_finite() {
        return m;
    }
    m + values.map(|v| (v - m).exp()).sum::<f64>().ln()
}

fn usable_temperature(t: f64) -> f64 {
    if t.is_finite() && t > 0.0 {
        t
    } else {
        DEFAULT_TEMPERATURE
    }
}

fn ln_prior(prior: &[f64; 5]) -> [f64; 5] {
    let clean = prior.map(|p| if p.is_finite() && p > 0.0 { p } else { 0.0 });
    let s: f64 = clean.iter().sum();
    if s > 0.0 && s.is_finite() {
        clean.map(|p| (p / s).ln())
    } else {
        [(0.2f64).ln(); 5]
    }
}

/// The probability `p` of day type `kind` in a posterior, or `None` for an episode kind.
pub fn prob_of(post: &DayTypePosterior, kind: PatternKind) -> Option<f64> {
    crate::templates::intraday_index(kind).map(|i| post.probs[i].p)
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIFORM: [f64; 5] = [0.2; 5];

    #[test]
    fn not_ready_ignores_bars() {
        let mut f = DayTypeFilter::default();
        assert!(!f.on_bar_5m(10.0, 5));
        f.reset(0.0, 10.0);
        assert!(!f.on_bar_5m(10.0, 5));
        f.reset(0.02, 10.0);
        assert!(f.on_bar_5m(10.1, 5));
        assert!(!f.on_bar_5m(10.1, 5), "same step twice");
        assert!(!f.on_bar_5m(f64::NAN, 10));
        assert!(f.on_bar_5m(10.2, 10));
        assert_eq!(f.step(), 2);
    }

    #[test]
    fn llr_matches_the_girsanov_sum() {
        let closes: Vec<(u16, f64)> = (1..=78u16)
            .map(|j| (j * 5, 10.0 * (0.02 * 1.5 * f64::from(j) / 78.0).exp()))
            .collect();
        let f = DayTypeFilter::replay(0.85, 0.02, 10.0, &closes);
        for (i, t) in BANK.templates.iter().enumerate() {
            let mut xp = 0.0;
            let (mut a, mut b) = (0.0, 0.0);
            for (j, &(_, c)) in closes.iter().enumerate() {
                let x = (c / 10.0f64).ln() / 0.02;
                a += t.deriv[j] * (x - xp);
                b += t.deriv[j].powi(2) * DELTA;
                xp = x;
            }
            let expect = (a - 0.5 * b) / (0.85 * 0.85);
            assert!((f.llrs()[i] - expect).abs() < 1e-9, "template {i}");
        }
    }

    #[test]
    fn gap_of_one_step_equals_fast_path_and_gaps_are_consistent() {
        // A linear path makes the aggregated observation exact for linear templates.
        let px = |j: u16| 10.0 * (0.02 * 2.0 * f64::from(j) / 78.0).exp();
        let mut full = DayTypeFilter::new(0.85);
        full.reset(0.02, 10.0);
        let mut gappy = full.clone();
        for j in 1..=12u16 {
            full.on_bar_5m(px(j), j * 5);
            if j % 3 == 0 {
                gappy.on_bar_5m(px(j), j * 5);
            }
        }
        for r in [BANK.ranges[1].clone(), BANK.ranges[3].clone()] {
            for i in r {
                assert!((full.llrs()[i] - gappy.llrs()[i]).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn huge_moves_stay_finite() {
        let mut f = DayTypeFilter::new(0.85);
        f.reset(0.001, 10.0);
        f.on_bar_5m(1000.0, 5);
        f.on_bar_5m(0.001, 10);
        let p = f.posterior(&UNIFORM, 0.5, Ts(0));
        let s: f64 = p.probs.iter().map(|q| q.p).sum();
        assert!((s - 1.0).abs() < 1e-9);
        assert!(
            p.probs
                .iter()
                .all(|q| q.p.is_finite() && q.lo <= q.p && q.p <= q.hi)
        );
        assert!(p.drift_path.iter().all(|d| d.is_finite()));
    }

    #[test]
    fn at_the_open_the_posterior_is_the_prior() {
        let mut f = DayTypeFilter::new(0.85);
        f.reset(0.02, 10.0);
        let prior = [1.0, 2.0, 3.0, 4.0, 10.0];
        let p = f.posterior(&prior, 1.5, Ts(0));
        for (k, q) in p.probs.iter().enumerate() {
            assert!((q.p - prior[k] / 20.0).abs() < 1e-12);
            assert!(q.hi - q.lo >= 2.0 * INTERVAL_MIN_HALF - 1e-12 || q.lo == 0.0);
        }
        assert_eq!(p.drift_path.len(), 78);
        assert_eq!(p.best.len(), 5);
        assert_eq!(p.temperature, 1.5);
        // Uniform within each class: TrendUp contributes A·Δ averaged, TrendDown cancels it.
        let total: f64 = p.drift_path.iter().sum();
        let spike_mean_end = BANK.templates[BANK.ranges[0].clone()]
            .iter()
            .map(|t| t.path[78])
            .sum::<f64>()
            / 36.0;
        let expect = 0.05 * spike_mean_end + 0.10 * 1.75 - 0.15 * spike_mean_end - 0.20 * 1.75;
        assert!((total - expect).abs() < 1e-9, "{total} vs {expect}");
        // Each class's own path, weighted by the class probabilities, gives back the posterior-mean path.
        assert_eq!(p.type_drift_paths.len(), 5);
        for (j, d) in p.drift_path.iter().enumerate() {
            let mix: f64 = (0..5).map(|k| p.probs[k].p * p.type_drift_paths[k][j]).sum();
            assert!((mix - d).abs() < 1e-12, "step {j}: {mix} vs {d}");
        }
        let up: f64 = p.type_drift_paths[1].iter().sum();
        assert!(
            (up - 1.75).abs() < 1e-9,
            "TrendUp's own path ends at its mean amplitude, {up}"
        );
    }

    #[test]
    fn bad_prior_and_temperature_fall_back() {
        let f = DayTypeFilter::replay(0.85, 0.02, 10.0, &[(5, 10.1)]);
        let a = f.posterior(&[f64::NAN, -1.0, 0.0, 0.0, 0.0], f64::NAN, Ts(0));
        let b = f.posterior(&UNIFORM, DEFAULT_TEMPERATURE, Ts(0));
        assert_eq!(a, b);
    }

    #[test]
    fn log_sum_exp_is_stable() {
        let v = [1000.0, 1000.0];
        assert!((log_sum_exp(v.iter().copied()) - (1000.0 + 2f64.ln())).abs() < 1e-9);
        assert_eq!(log_sum_exp(std::iter::empty()), f64::NEG_INFINITY);
    }
}
