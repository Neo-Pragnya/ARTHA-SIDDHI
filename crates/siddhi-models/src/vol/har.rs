//! Pooled log HAR-RV fitted by ridge least squares on the 3×3 normal equations (docs/07 §2).

use crate::linalg::solve_spd3;

/// Ridge added to the diagonal of the normal equations.
pub const HAR_RIDGE: f64 = 1e-3;
/// Sessions of history a row needs (today plus 21 earlier sessions for the monthly mean).
pub const HAR_LAGS: usize = 22;

/// A fitted pooled HAR model on demeaned log realised variance.
#[derive(Debug, Clone, PartialEq)]
pub struct HarFit {
    /// Coefficients `(b_d, b_w, b_m)` on the daily, weekly (5) and monthly (22) means of demeaned `ln RV`.
    pub b: [f64; 3],
    /// Residual variance `s²` of the fit (log units).
    pub s2: f64,
    /// Rows in the pooled fit.
    pub rows: usize,
    /// Rows contributed by each input series, in input order.
    pub rows_per_series: Vec<usize>,
}

impl HarFit {
    /// The demeaned one-step prediction `ŷ` from the last 22 demeaned values (oldest first); `None` if shorter.
    pub fn predict_demeaned(&self, y: &[f64]) -> Option<f64> {
        let x = regressors(y, y.len().checked_sub(1)?)?;
        Some(self.b[0] * x[0] + self.b[1] * x[1] + self.b[2] * x[2])
    }

    /// The forecast of next session's realised variance from a symbol's `ln RV` history (oldest first):
    /// `exp(ȳ + ŷ + s²/2)`, with `ȳ` the mean of `ln_rv`. `None` with fewer than 22 values.
    pub fn forecast_rv(&self, ln_rv: &[f64]) -> Option<f64> {
        if ln_rv.len() < HAR_LAGS {
            return None;
        }
        let ybar = mean(ln_rv);
        let tail: Vec<f64> = ln_rv[ln_rv.len() - HAR_LAGS..].iter().map(|v| v - ybar).collect();
        let yhat = self.predict_demeaned(&tail)?;
        Some((ybar + yhat + 0.5 * self.s2).exp())
    }
}

fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len() as f64
}

/// `(y_d, mean(y_{d−4..d}), mean(y_{d−21..d}))`, or `None` if `d < 21`.
fn regressors(y: &[f64], d: usize) -> Option<[f64; 3]> {
    if d + 1 < HAR_LAGS || d >= y.len() {
        return None;
    }
    let w = y[d - 4..=d].iter().sum::<f64>() / 5.0;
    let m = y[d + 1 - HAR_LAGS..=d].iter().sum::<f64>() / HAR_LAGS as f64;
    Some([y[d], w, m])
}

/// Fits the pooled HAR on several `ln RV` series (each oldest first), each demeaned by its own mean (fixed effects).
///
/// Every symbol-day with 22 sessions of history and a next value is a row. Returns `None` if there are fewer
/// than 4 rows or the normal equations are singular.
pub fn fit_har(series: &[&[f64]]) -> Option<HarFit> {
    let mut xtx = [[0.0f64; 3]; 3];
    let mut xty = [0.0f64; 3];
    let mut rows_per_series = Vec::with_capacity(series.len());
    let mut rows = 0usize;
    let mut demeaned: Vec<Vec<f64>> = Vec::with_capacity(series.len());
    for s in series {
        if s.is_empty() {
            rows_per_series.push(0);
            demeaned.push(Vec::new());
            continue;
        }
        let ybar = mean(s);
        let y: Vec<f64> = s.iter().map(|v| v - ybar).collect();
        let mut n = 0;
        for d in HAR_LAGS - 1..y.len().saturating_sub(1) {
            let Some(x) = regressors(&y, d) else { continue };
            let t = y[d + 1];
            for i in 0..3 {
                for j in 0..3 {
                    xtx[i][j] += x[i] * x[j];
                }
                xty[i] += x[i] * t;
            }
            n += 1;
        }
        rows += n;
        rows_per_series.push(n);
        demeaned.push(y);
    }
    if rows < 4 {
        return None;
    }
    for (i, row) in xtx.iter_mut().enumerate() {
        row[i] += HAR_RIDGE;
    }
    let b = solve_spd3(&xtx, &xty)?;
    let mut rss = 0.0;
    for y in &demeaned {
        for d in HAR_LAGS - 1..y.len().saturating_sub(1) {
            let Some(x) = regressors(y, d) else { continue };
            let e = y[d + 1] - (b[0] * x[0] + b[1] * x[1] + b[2] * x[2]);
            rss += e * e;
        }
    }
    let s2 = rss / (rows.saturating_sub(3).max(1)) as f64;
    Some(HarFit {
        b,
        s2,
        rows,
        rows_per_series,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::{RngKey, rng_for};
    use rand_distr::{Distribution, StandardNormal};

    /// Simulates a HAR panel with symbol fixed effects and recovers the coefficients.
    #[test]
    fn recovers_known_coefficients() {
        let b_true = [0.35, 0.30, 0.20];
        let sd = 0.4;
        let mut rng = rng_for(&RngKey::new(11, artha_core::rng::tag::TEST + 3, 0, 0));
        let mut panel: Vec<Vec<f64>> = Vec::new();
        for i in 0..40 {
            let level = -9.0 + 0.05 * f64::from(i);
            let mut y: Vec<f64> = vec![0.0; HAR_LAGS];
            for _ in 0..800 {
                let d = y.len() - 1;
                let x = regressors(&y, d).unwrap();
                let e: f64 = StandardNormal.sample(&mut rng);
                y.push(b_true[0] * x[0] + b_true[1] * x[1] + b_true[2] * x[2] + sd * e);
            }
            // drop the burn-in, add the fixed effect
            panel.push(y[200..].iter().map(|v| v + level).collect());
        }
        let refs: Vec<&[f64]> = panel.iter().map(Vec::as_slice).collect();
        let fit = fit_har(&refs).unwrap();
        println!("HAR fit b = {:?}, s2 = {:.4}, rows = {}", fit.b, fit.s2, fit.rows);
        for k in 0..3 {
            assert!(
                (fit.b[k] - b_true[k]).abs() < 0.05,
                "b[{k}] = {} vs {}",
                fit.b[k],
                b_true[k]
            );
        }
        assert!((fit.s2 - sd * sd).abs() < 0.02, "s2 = {}", fit.s2);
        assert_eq!(fit.rows_per_series[0], 600);
    }

    #[test]
    fn too_short_is_none() {
        let s = vec![1.0; 10];
        assert!(fit_har(&[&s]).is_none());
        let fit = HarFit {
            b: [0.5, 0.0, 0.0],
            s2: 0.0,
            rows: 0,
            rows_per_series: vec![],
        };
        assert!(fit.forecast_rv(&s).is_none());
        let s = vec![-8.0; 30];
        let f = fit.forecast_rv(&s).unwrap();
        assert!((f - (-8.0f64).exp()).abs() < 1e-12);
    }
}
