use super::*;
use crate::stream::{RngKey, rng_for};
use rand_distr::{Distribution, StandardNormal};

fn cfg() -> SiddhiConfig {
    SiddhiConfig::default()
}

#[test]
fn ewma_seeds_then_follows_riskmetrics() {
    let mut m = VolModel::new(&cfg(), 1);
    let rets: Vec<f64> = (0..30).map(|i| 0.01 * (f64::from(i % 7) - 3.0)).collect();
    for (k, r) in rets.iter().enumerate() {
        assert_eq!(m.forecast_open(SymbolId(0)).is_some(), k >= EWMA_SEED);
        // RV equal to r² so ρ_oc = 1
        m.on_session_close(SymbolId(0), *r, r * r, &[]);
    }
    // naive reference
    let seed = &rets[..20];
    let mean = seed.iter().sum::<f64>() / 20.0;
    let mut v = seed.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / 19.0;
    for r in &rets[20..] {
        v = 0.94 * v + 0.06 * r * r;
    }
    let got = m.forecast_open(SymbolId(0)).unwrap();
    assert!((got - v.sqrt()).abs() < 1e-15, "{got} vs {}", v.sqrt());
}

#[test]
fn rho_oc_is_clamped() {
    let mut m = VolModel::new(&cfg(), 2);
    for k in 0..25 {
        let r = if k % 2 == 0 { 0.02 } else { -0.02 };
        m.on_session_close(SymbolId(0), r, 0.1 * r * r, &[]); // ratio 0.1 → clamp 0.5
        m.on_session_close(SymbolId(1), r, 3.0 * r * r, &[]); // ratio 3 → clamp 1.0
    }
    let s0 = &m.syms[0];
    let s1 = &m.syms[1];
    assert_eq!(s0.rho_oc(), 0.5);
    assert_eq!(s1.rho_oc(), 1.0);
    let f0 = m.forecast_open(SymbolId(0)).unwrap();
    let f1 = m.forecast_open(SymbolId(1)).unwrap();
    assert!((f0 * f0 * 2.0 - f1 * f1).abs() < 1e-15);
}

#[test]
fn intraday_update_follows_pace() {
    let mut m = VolModel::new(&cfg(), 1);
    for k in 0..30 {
        let r = 0.015 * if k % 2 == 0 { 1.0 } else { -1.0 };
        m.on_session_close(SymbolId(0), r, r * r, &[]);
    }
    let s0 = m.forecast_open(SymbolId(0)).unwrap();
    let var = s0 * s0;
    let at_open = m.forecast(SymbolId(0), 0, 0.0).unwrap();
    assert!((at_open.sigma_day - s0).abs() < 1e-15);
    assert!((at_open.sigma_rem - s0).abs() < 1e-15);
    assert_eq!(at_open.method, VolMethod::Ewma);
    assert!(at_open.har.is_none());
    // on pace: unchanged
    let t = 195u16;
    let u = m.cum_share(t);
    let on = m.forecast(SymbolId(0), t, var * u).unwrap();
    assert!((on.sigma_day - s0).abs() < 1e-12);
    assert!((on.sigma_rem.powi(2) - var * (1.0 - u)).abs() < 1e-15);
    assert!((on.sigma_min.powi(2) - var * m.seasonal()[usize::from(t)]).abs() < 1e-15);
    // twice the pace at τ = 0.5: κ = 0.5/0.75
    let hot = m.forecast(SymbolId(0), t, 2.0 * var * u).unwrap();
    let want = var * 2.0f64.powf(0.5 / 0.75);
    assert!((hot.sigma_day.powi(2) - want).abs() < 1e-15);
    // full session: κ = 1/1.25
    let end = m.forecast(SymbolId(0), 390, 3.0 * var).unwrap();
    assert!((end.sigma_day.powi(2) - var * 3.0f64.powf(0.8)).abs() < 1e-12);
    assert!(end.sigma_rem.abs() < 1e-7);
    assert_eq!(end.sigma_min, 0.0);
}

/// A panel with HAR dynamics: once enough rows exist, the forecast blends in HAR.
#[test]
fn har_enters_blend_with_enough_history() {
    let n_sym = 60;
    let days = 120;
    let mut rng = rng_for(&RngKey::new(3, artha_core::rng::tag::TEST + 4, 0, 0));
    let mut rets = vec![Vec::new(); n_sym];
    let mut rvs = vec![Vec::new(); n_sym];
    for i in 0..n_sym {
        let mut y = vec![0.0f64; 22];
        for _ in 0..days {
            let d = y.len() - 1;
            let w = y[d - 4..=d].iter().sum::<f64>() / 5.0;
            let mo = y[d - 21..=d].iter().sum::<f64>() / 22.0;
            let e: f64 = StandardNormal.sample(&mut rng);
            y.push(0.4 * y[d] + 0.3 * w + 0.2 * mo + 0.3 * e);
            let rv = (-8.5 + y[d + 1]).exp();
            let z: f64 = StandardNormal.sample(&mut rng);
            rets[i].push(rv.sqrt() * z);
            rvs[i].push(rv);
        }
    }
    let mins: Vec<Vec<Vec<f64>>> = vec![Vec::new(); n_sym];
    let mut m = VolModel::new(&cfg(), n_sym);
    m.warm_up(&rets, &rvs, &mins);
    let fit = m.har_fit().unwrap();
    assert!(fit.rows >= HAR_MIN_POOLED_ROWS, "rows {}", fit.rows);
    let f = m.forecast(SymbolId(0), 0, 0.0).unwrap();
    assert_eq!(f.method, VolMethod::Blend);
    assert!(f.har.is_some() && f.ewma.is_some());

    // warm_up equals a manual replay
    let mut m2 = VolModel::new(&cfg(), n_sym);
    for d in 0..days {
        for i in 0..n_sym {
            m2.on_session_close(SymbolId(i as u32), rets[i][d], rvs[i][d], &[]);
        }
        m2.on_session_open(d as u32 + 1);
    }
    assert_eq!(
        m2.forecast(SymbolId(5), 100, 1e-4),
        m.forecast(SymbolId(5), 100, 1e-4)
    );
}

#[test]
fn seasonal_learned_from_minute_returns() {
    let mut m = VolModel::new(&cfg(), 3);
    let mut prof = vec![1e-8; 390];
    for (t, p) in prof.iter_mut().enumerate() {
        if t < 30 {
            *p = 4e-8;
        }
    }
    for d in 0..30u32 {
        for i in 0..3u32 {
            m.on_session_close(SymbolId(i), 0.01, 1e-4, &prof);
        }
        m.on_session_open(d + 1);
    }
    let u = m.seasonal();
    assert!((u.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    assert!(u[5] > 3.0 * u[200], "{} vs {}", u[5], u[200]);
}

#[test]
fn pace_handles_degenerate_denominator() {
    assert_eq!(pace(1.0, 0.0, 0.5), 1.0);
    assert_eq!(pace(2.0, 1.0, 0.5), 4.0);
}
