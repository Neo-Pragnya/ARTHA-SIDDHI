use super::*;
use crate::vol::prior_seasonal;
use artha_core::inference::CalibrationStatus;

fn long_req(mu: f64, a: f64, b: f64) -> OutcomeRequest<'static> {
    let e = 100.0;
    OutcomeRequest {
        side: Side::Long,
        entry: e,
        stop: e * (-b).exp(),
        target: e * a.exp(),
        horizon_min: 390,
        minute: 0,
        vol: VolInput::Constant { sigma_min: 0.003 },
        drift: DriftInput::Constant { mu_min: mu },
        shocks: Shocks::Gaussian,
        pairs: 2048,
        stop_slip_r: 0.0,
        entry_stage: None,
    }
}

#[test]
fn analytic_limits_and_symmetry() {
    assert!((barrier_prob_analytic(0.0, 0.01, 0.02, 0.01) - 1.0 / 3.0).abs() < 1e-15);
    // tiny drift uses the limit
    assert!((barrier_prob_analytic(1e-15, 0.01, 0.02, 0.01) - 0.01 / 0.03).abs() < 1e-15);
    for &(mu, a, b) in &[(0.001, 0.02, 0.01), (-0.002, 0.01, 0.03), (0.05, 0.01, 0.01)] {
        let p = barrier_prob_analytic(mu, 0.01, a, b);
        let q = barrier_prob_analytic(-mu, 0.01, b, a);
        assert!((p + q - 1.0).abs() < 1e-12, "{p} + {q}");
        // direct formula where it does not overflow
        let k = 2.0 * mu / 1e-4;
        let direct = (1.0 - (k * b).exp()) / ((-k * a).exp() - (k * b).exp());
        assert!((p - direct).abs() < 1e-9, "{p} vs {direct}");
    }
    // huge drift: no overflow
    assert!((barrier_prob_analytic(10.0, 0.001, 0.05, 0.05) - 1.0).abs() < 1e-12);
    assert!(barrier_prob_analytic(-10.0, 0.001, 0.05, 0.05) < 1e-12);
    // continuity across the limit threshold
    let p0 = barrier_prob_analytic(0.0, 0.01, 0.02, 0.01);
    let p1 = barrier_prob_analytic(1e-9, 0.01, 0.02, 0.01);
    assert!((p0 - p1).abs() < 1e-6);
}

/// docs/07 §6.3: Gaussian shocks, constant σ and μ, long horizon — within three standard errors of §6.1.
#[test]
fn simulation_matches_closed_form() {
    let mut i = 0;
    for &mu in &[-0.0003, 0.0, 0.0003] {
        for &a in &[0.006, 0.012] {
            for &b in &[0.006, 0.010] {
                let req = long_req(mu, a, b);
                let key = RngKey::new(42, artha_core::rng::tag::OUTCOME, i, 0);
                i += 1;
                let sim = simulate_outcome(&req, &key).unwrap();
                let p = barrier_prob_analytic(mu, 0.003, a, b);
                let z = (sim.p_target - p) / sim.se_target.max(1e-9);
                println!(
                    "mu={mu:+.4} a={a} b={b}: sim {:.4} ± {:.4}, analytic {p:.4}, z {z:+.2}, timeout {:.4}",
                    sim.p_target, sim.se_target, sim.p_timeout
                );
                assert!(sim.p_timeout < 1e-3);
                assert!(z.abs() < 3.0, "z = {z}");
            }
        }
    }
}

#[test]
fn probabilities_sum_to_one_and_are_deterministic() {
    let seasonal = prior_seasonal();
    let drift = vec![0.02; 78];
    let req = OutcomeRequest {
        side: Side::Long,
        entry: 50.0,
        stop: 49.5,
        target: 51.0,
        horizon_min: 90,
        minute: 47,
        vol: VolInput::Seasonal {
            sigma2_day: 0.02f64.powi(2),
            seasonal: &seasonal,
        },
        drift: DriftInput::Posterior {
            path_5m: &drift,
            sigma_day: 0.02,
            shrink: 0.5,
            cap: 0.75,
        },
        shocks: Shocks::StudentT(5.0),
        pairs: 2048,
        stop_slip_r: 0.05,
        entry_stage: None,
    };
    let key = RngKey::new(1, artha_core::rng::tag::OUTCOME, 3, 77);
    let a = simulate_outcome(&req, &key).unwrap();
    let b = simulate_outcome(&req, &key).unwrap();
    assert_eq!(a, b);
    assert!((a.p_target + a.p_stop + a.p_timeout - 1.0).abs() < 1e-12);
    assert!(a.p_timeout > 0.0 && a.p_target > 0.0 && a.p_stop > 0.0);
    assert_eq!(a.n_paths, 4096);
    assert_eq!(a.horizon_min, 90);
    assert!(a.r_quantiles.windows(2).all(|w| w[0] <= w[1]));
    assert!(a.mae_r_q50 <= a.mae_r_q95 && a.mae_r_q95 <= 1.0 + 1e-12);
    assert!((a.r_stop + 1.05).abs() < 1e-12);
    let c = simulate_outcome(&req, &RngKey::new(2, artha_core::rng::tag::OUTCOME, 3, 77)).unwrap();
    assert_ne!(a.p_target, c.p_target);
}

#[test]
fn monotone_in_target_stop_and_drift() {
    let key = RngKey::new(9, artha_core::rng::tag::OUTCOME, 0, 0);
    let p = |mu: f64, a: f64, b: f64| simulate_outcome(&long_req(mu, a, b), &key).unwrap().p_target;
    let base = p(0.0, 0.010, 0.008);
    assert!(p(0.0, 0.014, 0.008) < base, "farther target");
    assert!(p(0.0, 0.010, 0.012) > base, "farther stop");
    assert!(p(0.0003, 0.010, 0.008) > base, "more drift");
    assert!(p(-0.0003, 0.010, 0.008) < base, "less drift");
}

#[test]
fn drift_path_maps_to_minutes_and_is_capped() {
    let seasonal = prior_seasonal();
    let path = [1.0, 2.0, 3.0];
    let mut req = OutcomeRequest {
        side: Side::Long,
        entry: 10.0,
        stop: 9.9,
        target: 10.2,
        horizon_min: 20,
        minute: 12, // 2 five-minute bars done; minutes 13..15 are in step 2 → path[0]
        vol: VolInput::Seasonal {
            sigma2_day: 1e-4,
            seasonal: &seasonal,
        },
        drift: DriftInput::Posterior {
            path_5m: &path,
            sigma_day: 0.01,
            shrink: 0.5,
            cap: 100.0,
        },
        shocks: Shocks::Gaussian,
        pairs: 4,
        stop_slip_r: 0.0,
        entry_stage: None,
    };
    let (sig, mu, drift, sd) = req.minute_paths();
    assert_eq!(mu.len(), 20);
    let per = |v: f64| 0.5 * 0.01 * v / 5.0;
    assert!((mu[0] - per(1.0)).abs() < 1e-18 && (mu[2] - per(1.0)).abs() < 1e-18);
    assert!((mu[3] - per(2.0)).abs() < 1e-18 && (mu[7] - per(2.0)).abs() < 1e-18);
    assert!((mu[8] - per(3.0)).abs() < 1e-18 && (mu[12] - per(3.0)).abs() < 1e-18);
    assert_eq!(mu[13], 0.0); // beyond the path
    assert!((sig[0].powi(2) - 1e-4 * seasonal[12]).abs() < 1e-18);
    assert!((sd.powi(2) - sig.iter().map(|s| s * s).sum::<f64>()).abs() < 1e-15);
    assert!((drift - mu.iter().sum::<f64>()).abs() < 1e-15);
    // cap
    req.drift = DriftInput::Posterior {
        path_5m: &path,
        sigma_day: 0.01,
        shrink: 0.5,
        cap: 0.1,
    };
    let (_, _, drift, sd) = req.minute_paths();
    assert!((drift - 0.1 * sd).abs() < 1e-15);
    // a short plan sees the drift reversed
    req.side = Side::Short;
    req.stop = 10.1;
    req.target = 9.8;
    let (_, _, d_short, _) = req.minute_paths();
    assert!((d_short + drift).abs() < 1e-15);
}

#[test]
fn short_mirrors_long() {
    let long = long_req(0.0001, 0.01, 0.008);
    let short = OutcomeRequest {
        side: Side::Short,
        stop: 100.0 * 0.008f64.exp(),
        target: 100.0 * (-0.01f64).exp(),
        drift: DriftInput::Constant { mu_min: -0.0001 },
        ..long
    };
    let key = RngKey::new(5, artha_core::rng::tag::OUTCOME, 1, 1);
    let l = simulate_outcome(&long, &key).unwrap();
    let s = simulate_outcome(&short, &key).unwrap();
    assert!(
        (l.p_target - s.p_target).abs() < 0.005,
        "{} vs {}",
        l.p_target,
        s.p_target
    );
}

#[test]
fn horizon_is_cut_at_the_close_and_requests_validated() {
    let mut req = long_req(0.0, 0.01, 0.01);
    req.minute = 385;
    let r = simulate_outcome(&req, &RngKey::new(1, artha_core::rng::tag::OUTCOME, 0, 0)).unwrap();
    assert_eq!(r.horizon_min, 5);
    req.minute = 390;
    let r = simulate_outcome(&req, &RngKey::new(1, artha_core::rng::tag::OUTCOME, 0, 0)).unwrap();
    assert_eq!(r.p_timeout, 1.0);
    assert_eq!(r.r_quantiles, [0.0; 5]);
    let mut bad = long_req(0.0, 0.01, 0.01);
    bad.stop = 101.0;
    assert!(simulate_outcome(&bad, &RngKey::new(1, artha_core::rng::tag::OUTCOME, 0, 0)).is_err());
    bad = long_req(0.0, 0.01, 0.01);
    bad.shocks = Shocks::StudentT(2.0);
    assert!(simulate_outcome(&bad, &RngKey::new(1, artha_core::rng::tag::OUTCOME, 0, 0)).is_err());
}

#[test]
fn analytic_outcome_and_finish() {
    let req = long_req(0.0, 0.02, 0.01);
    let raw = estimate_outcome(
        &req,
        OutcomeMethod::Analytic,
        &RngKey::new(0, artha_core::rng::tag::OUTCOME, 0, 0),
    )
    .unwrap();
    assert!((raw.p_target - 1.0 / 3.0).abs() < 1e-12);
    assert_eq!(raw.p_timeout, 0.0);
    assert_eq!(raw.method, OutcomeMethod::Analytic);

    let sim = simulate_outcome(&req, &RngKey::new(0, artha_core::rng::tag::OUTCOME, 0, 0)).unwrap();
    let p = Prob::uncalibrated(sim.p_target);
    let est = finish_estimate(&sim, p, 0.0, req.entry - req.stop);
    assert!((est.exp_r_gross - sim.mean_r).abs() < 1e-12);
    let p = Prob {
        lo: sim.p_target - 0.05,
        hi: sim.p_target + 0.05,
        status: CalibrationStatus::Shrunk,
        n: 40,
        ..Prob::uncalibrated(sim.p_target)
    };
    let est = finish_estimate(&sim, p, 0.02, req.entry - req.stop);
    let cost_r = 0.02 / (req.entry - req.stop);
    assert!((est.exp_r_net - (sim.mean_r - cost_r)).abs() < 1e-12);
    let want_lo = est.exp_r_net - 0.05 * (sim.r_target - sim.r_stop);
    assert!((est.exp_r_net_lo - want_lo).abs() < 1e-12);
}

#[test]
fn second_moment_matches_the_paths() {
    // With no reweighting and no cost, r2_net_lo is the mean of R² over the simulated paths.
    let req = long_req(0.0, 0.08, 0.06);
    let key = RngKey::new(3, artha_core::rng::tag::OUTCOME, 0, 0);
    let sim = simulate_outcome(&req, &key).unwrap();
    assert!(sim.p_timeout > 0.0, "the case must exercise timeouts");
    let est = finish_estimate(&sim, Prob::uncalibrated(sim.p_target), 0.0, req.entry - req.stop);
    let raw_lo = Prob {
        lo: sim.p_target,
        ..Prob::uncalibrated(sim.p_target)
    };
    let exact = finish_estimate(&sim, raw_lo, 0.0, req.entry - req.stop);
    let by_parts = sim.p_target * sim.r_target.powi(2)
        + sim.p_stop * sim.r_stop.powi(2)
        + sim.p_timeout * sim.mean_r2_timeout;
    assert!((exact.r2_net_lo - by_parts).abs() < 1e-12);
    assert!(est.r2_net_lo > 0.0);
    // A cost shifts every outcome: E[(R − c)²] = E[R²] − 2c·E[R] + c².
    let c = 0.1;
    let shifted = second_moment_r(&sim, sim.p_target, c);
    let want = by_parts - 2.0 * c * sim.mean_r + c * c;
    assert!((shifted - want).abs() < 1e-9, "{shifted} vs {want}");
}

#[test]
fn analytic_second_moment_uses_two_outcomes() {
    let req = long_req(0.0, 0.02, 0.01);
    let raw = outcome_analytic(&req).unwrap();
    let p = Prob {
        lo: raw.p_target - 0.1,
        ..Prob::uncalibrated(raw.p_target)
    };
    let est = finish_estimate(&raw, p, 0.0, req.entry - req.stop);
    let lo = raw.p_target - 0.1;
    let want = lo * raw.r_target.powi(2) + (1.0 - lo) * raw.r_stop.powi(2);
    assert!((est.r2_net_lo - want).abs() < 1e-12);
}
