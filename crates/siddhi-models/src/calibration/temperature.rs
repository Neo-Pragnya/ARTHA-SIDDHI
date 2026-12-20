//! Temperature scaling of the day-type posterior (Guo et al. 2017; docs/07 §4.3) by golden-section search.

use artha_core::inference::CalibrationStatus;

/// Labelled symbol-days needed before the temperature is fitted.
pub const TEMPERATURE_MIN_CASES: u32 = 200;
/// Search interval of the temperature.
pub const TEMPERATURE_RANGE: (f64, f64) = (0.5, 6.0);

/// The day-type temperature with its status and the labelled symbol-days behind it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TemperatureFit {
    /// Temperature `T`.
    pub t: f64,
    /// `Uncalibrated` (default `T`) or `Calibrated` (fitted).
    pub status: CalibrationStatus,
    /// Labelled symbol-days used.
    pub n: u32,
}

impl TemperatureFit {
    /// The default temperature, uncalibrated.
    pub fn default_for(t: f64) -> Self {
        Self {
            t,
            status: CalibrationStatus::Uncalibrated,
            n: 0,
        }
    }
}

/// Minimises a unimodal `f` on `[lo, hi]` by golden-section search to an interval narrower than `tol`.
pub fn golden_section_min(f: impl Fn(f64) -> f64, lo: f64, hi: f64, tol: f64) -> f64 {
    let g = (5f64.sqrt() - 1.0) / 2.0;
    let (mut a, mut b) = (lo.min(hi), lo.max(hi));
    let mut c = b - g * (b - a);
    let mut d = a + g * (b - a);
    let (mut fc, mut fd) = (f(c), f(d));
    let mut guard = 0;
    while (b - a) > tol && guard < 200 {
        guard += 1;
        if fc <= fd {
            b = d;
            d = c;
            fd = fc;
            c = b - g * (b - a);
            fc = f(c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + g * (b - a);
            fd = f(d);
        }
    }
    f64::midpoint(a, b)
}

/// Fits the day-type temperature: the minimiser of `loss(T)` (log loss of the 11:00 posterior at `T` against the
/// retrospective labels of earlier sessions) on `[0.5, 6]` once `n_labelled ≥ 200`; otherwise the default.
pub fn fit_day_temperature(n_labelled: u32, default_t: f64, loss: impl Fn(f64) -> f64) -> TemperatureFit {
    if n_labelled < TEMPERATURE_MIN_CASES {
        return TemperatureFit::default_for(default_t);
    }
    let t = golden_section_min(loss, TEMPERATURE_RANGE.0, TEMPERATURE_RANGE.1, 1e-4);
    TemperatureFit {
        t,
        status: CalibrationStatus::Calibrated,
        n: n_labelled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_section_finds_minimum() {
        let x = golden_section_min(|t| (t - 2.3).powi(2) + 1.0, 0.5, 6.0, 1e-6);
        assert!((x - 2.3).abs() < 1e-5);
        let x = golden_section_min(|t| t, 0.5, 6.0, 1e-6);
        assert!((x - 0.5).abs() < 1e-5);
    }

    /// Temperature recovers a known scaling: logits generated at T = 2 and labels drawn from them.
    #[test]
    fn temperature_fit_recovers_scale() {
        use crate::stream::{RngKey, rng_for};
        use rand::RngExt;
        let mut rng = rng_for(&RngKey::new(1, artha_core::rng::tag::TEST + 1, 0, 0));
        let true_t = 2.0;
        let mut cases: Vec<([f64; 3], usize)> = Vec::new();
        for _ in 0..4000 {
            let l: [f64; 3] = [
                rng.random::<f64>() * 6.0,
                rng.random::<f64>() * 6.0,
                rng.random::<f64>() * 6.0,
            ];
            let p = softmax(&l, true_t);
            let u: f64 = rng.random();
            let y = if u < p[0] {
                0
            } else if u < p[0] + p[1] {
                1
            } else {
                2
            };
            cases.push((l, y));
        }
        let loss =
            |t: f64| -cases.iter().map(|(l, y)| softmax(l, t)[*y].ln()).sum::<f64>() / cases.len() as f64;
        let fit = fit_day_temperature(4000, 1.5, loss);
        println!("fitted T = {:.3}", fit.t);
        assert_eq!(fit.status, CalibrationStatus::Calibrated);
        assert!((fit.t - true_t).abs() < 0.2);
        let few = fit_day_temperature(199, 1.5, |_| 0.0);
        assert_eq!(few, TemperatureFit::default_for(1.5));
    }

    fn softmax(l: &[f64; 3], t: f64) -> [f64; 3] {
        let m = l.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let e = l.map(|x| ((x - m) / t).exp());
        let s: f64 = e.iter().sum();
        e.map(|x| x / s)
    }
}
