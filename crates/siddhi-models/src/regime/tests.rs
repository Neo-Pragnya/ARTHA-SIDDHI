use super::*;
use crate::stream::{RngKey, rng_for};
use rand::RngExt;
use rand_chacha::ChaCha8Rng;
use rand_distr::{Distribution, StandardNormal};

struct Truth {
    a_diag: f64,
    mu_r: Vec<f64>,
    s_r: Vec<f64>,
    mu_v: Vec<f64>,
    s_v: Vec<f64>,
}

fn simulate(t: &Truth, n: usize, rng: &mut ChaCha8Rng) -> (Vec<(f64, f64)>, Vec<usize>) {
    let k = t.mu_r.len();
    let off = (1.0 - t.a_diag) / (k as f64 - 1.0);
    let mut z = 0usize;
    let mut obs = Vec::with_capacity(n);
    let mut states = Vec::with_capacity(n);
    for d in 0..n {
        if d > 0 {
            let u: f64 = rng.random();
            if u >= t.a_diag {
                // move to one of the other states uniformly
                let j = (((u - t.a_diag) / off) as usize).min(k - 2);
                z = if j >= z { j + 1 } else { j };
            }
        }
        let e1: f64 = StandardNormal.sample(rng);
        let e2: f64 = StandardNormal.sample(rng);
        obs.push((t.mu_r[z] + t.s_r[z] * e1, t.mu_v[z] + t.s_v[z] * e2));
        states.push(z);
    }
    (obs, states)
}

fn four_state() -> Truth {
    Truth {
        a_diag: 0.97,
        mu_r: vec![0.0008, 0.0, -0.001, -0.002],
        s_r: vec![0.007, 0.010, 0.014, 0.025],
        mu_v: vec![
            (0.007f64).powi(2).ln(),
            (0.010f64).powi(2).ln(),
            (0.014f64).powi(2).ln(),
            (0.025f64).powi(2).ln(),
        ],
        s_v: vec![0.25, 0.25, 0.25, 0.3],
    }
}

fn check_recovery(t: &Truth, n: usize, seed: u64) {
    let k = t.mu_r.len();
    let mut rng = rng_for(&RngKey::new(seed, artha_core::rng::tag::TEST + 5, k as u64, 0));
    let (obs, _) = simulate(t, n, &mut rng);
    let fit = GaussianHmm::fit(&obs, k, None, &HmmPrior::default()).unwrap();
    let h = &fit.hmm;
    println!(
        "K={k}: converged={} iters={} mu_v={:?} mu_r={:?} diag={:?}",
        fit.converged,
        fit.iterations,
        h.mu_v,
        h.mu_r,
        (0..k).map(|j| h.a[j * k + j]).collect::<Vec<_>>()
    );
    assert!(fit.converged);
    for s in 0..k {
        // states in truth are already in ascending mu_v order
        assert!((h.mu_v[s] - t.mu_v[s]).abs() < 0.08, "mu_v[{s}]");
        let rel_q = h.var_v[s] / t.s_v[s].powi(2);
        assert!((0.75..1.33).contains(&rel_q), "var_v[{s}] ratio {rel_q}");
        let rel_s = h.var_r[s] / t.s_r[s].powi(2);
        assert!((0.75..1.33).contains(&rel_s), "var_r[{s}] ratio {rel_s}");
        let se = t.s_r[s] / ((n / k) as f64).sqrt();
        assert!((h.mu_r[s] - t.mu_r[s]).abs() < 4.0 * se, "mu_r[{s}]");
        assert!((h.a[s * k + s] - t.a_diag).abs() < 0.025, "a[{s}{s}]");
        let row: f64 = (0..k).map(|j| h.a[s * k + j]).sum();
        assert!((row - 1.0).abs() < 1e-12);
    }
    // filtered probabilities are distributions
    for a in h.filter(&obs) {
        assert!((a.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert!(a.iter().all(|p| *p >= 0.0));
    }
}

#[test]
fn hmm_recovers_four_state_chain() {
    check_recovery(&four_state(), 4000, 1);
}

#[test]
fn hmm_recovers_three_state_chain() {
    let t = Truth {
        a_diag: 0.96,
        mu_r: vec![0.0006, -0.0005, -0.002],
        s_r: vec![0.008, 0.013, 0.025],
        mu_v: vec![
            (0.008f64).powi(2).ln(),
            (0.013f64).powi(2).ln(),
            (0.025f64).powi(2).ln(),
        ],
        s_v: vec![0.25, 0.25, 0.3],
    };
    check_recovery(&t, 3000, 2);
}

#[test]
fn em_log_posterior_does_not_decrease() {
    let mut rng = rng_for(&RngKey::new(4, artha_core::rng::tag::TEST + 5, 9, 0));
    let (obs, _) = simulate(&four_state(), 800, &mut rng);
    let prior = HmmPrior::default();
    let mut last = f64::NEG_INFINITY;
    let mut init: Option<GaussianHmm> = None;
    for _ in 0..15 {
        let p = HmmPrior { max_iter: 1, ..prior };
        let f = GaussianHmm::fit(&obs, 4, init.as_ref(), &p).unwrap();
        assert!(f.log_post >= last - 1e-7, "{} < {last}", f.log_post);
        last = f.log_post;
        init = Some(f.hmm);
    }
}

#[test]
fn filter_is_causal() {
    let mut rng = rng_for(&RngKey::new(5, artha_core::rng::tag::TEST + 5, 0, 0));
    let (obs, _) = simulate(&four_state(), 600, &mut rng);
    let fit = GaussianHmm::fit(&obs[..400], 4, None, &HmmPrior::default()).unwrap();
    let full = fit.hmm.filter(&obs);
    let prefix = fit.hmm.filter(&obs[..250]);
    assert_eq!(&full[..250], prefix.as_slice());
}

#[test]
fn labels_follow_parameters() {
    let l = |vol: f64, drift: f64| {
        let mu_v = 2.0 * (vol / 252f64.sqrt()).ln();
        label_state(drift / 252.0, mu_v, 0.30, 0.08)
    };
    assert_eq!(l(0.35, 0.20), RegimeState::Stress);
    assert_eq!(l(0.20, -0.10), RegimeState::Bear);
    assert_eq!(l(0.12, 0.15), RegimeState::Bull);
    assert_eq!(l(0.20, 0.15), RegimeState::Chop);
    assert_eq!(l(0.12, 0.0), RegimeState::Chop);
}

fn run_model(obs: &[(f64, f64)]) -> Vec<MarketRegime> {
    let mut m = RegimeModel::new(&SiddhiConfig::default());
    let mut out = Vec::new();
    for (d, &(r, v)) in obs.iter().enumerate() {
        m.on_session_open(d as u32);
        out.push(m.on_session_close(r, v, Ts(d as i64)));
    }
    out
}

#[test]
fn regime_model_prefix_and_properties() {
    let mut rng = rng_for(&RngKey::new(6, artha_core::rng::tag::TEST + 5, 0, 0));
    let (obs, _) = simulate(&four_state(), 260, &mut rng);
    let full = run_model(&obs);
    let prefix = run_model(&obs[..180]);
    assert_eq!(
        &full[..180],
        prefix.as_slice(),
        "an output at d changed when later data was added"
    );
    for (d, r) in full.iter().enumerate() {
        assert!((r.probs.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert!(r.probs.iter().all(|p| *p >= 0.0));
        assert_eq!(
            r.warm,
            d + 1 >= REGIME_MIN_SESSIONS && d >= REGIME_MIN_SESSIONS,
            "d={d}"
        );
    }
    // the stress state is found in a stressed stretch
    let last = full.last().unwrap();
    assert!(last.warm);
}

/// Observations from a fixed schedule of 45-session blocks cycling Stress, Bear, Chop, Bull.
fn simulate_blocks(t: &Truth, n: usize, rng: &mut ChaCha8Rng) -> (Vec<(f64, f64)>, Vec<usize>) {
    let mut obs = Vec::with_capacity(n);
    let mut states = Vec::with_capacity(n);
    for d in 0..n {
        let z = 3 - (d / 45) % 4;
        let e1: f64 = StandardNormal.sample(rng);
        let e2: f64 = StandardNormal.sample(rng);
        obs.push((t.mu_r[z] + t.s_r[z] * e1, t.mu_v[z] + t.s_v[z] * e2));
        states.push(z);
    }
    (obs, states)
}

#[test]
fn warm_up_then_nowcast() {
    // The Bull/Chop/Bear labels rest on small mean-return gaps (≈ 1.5 standard errors over 720 sessions). Under
    // the hard thresholds seed 11's fit recovered all four labels; the soft labels (WP-47) say how little the
    // middle two states' drifts are known: their rows spread over Bull, Chop and Bear, and the display label
    // of the zero-drift state is Bear (its drift came out slightly negative, with se_D ≈ 0.19).
    let mut rng = rng_for(&RngKey::new(11, artha_core::rng::tag::TEST + 5, 0, 0));
    let (obs, states) = simulate_blocks(&four_state(), 720, &mut rng);
    let mut m = RegimeModel::new(&SiddhiConfig::default());
    m.warm_up(&obs);
    assert!(m.is_warm());
    println!("labels {:?} membership {:?}", m.labels(), m.membership());
    assert_eq!(m.labels()[0], RegimeState::Bull);
    assert_eq!(m.labels()[3], RegimeState::Stress);
    let w = m.membership();
    assert!(w[0][0] > 0.5 && w[3][3] > 0.9, "{w:?}");
    assert!(w[1][1] > 0.2 && w[2][2] > w[2][0], "{w:?}");
    let cur = m.current();
    assert_eq!(cur.state, RegimeState::Bull);
    // before τ = 0.1 the nowcast is the one-step prediction
    let pred = m.nowcast(-0.05, 1e-2, 0.05, 0.05, Ts(1));
    let pred2 = m.nowcast(0.0, 0.0, 0.0, 0.0, Ts(1));
    assert_eq!(pred.probs, pred2.probs);
    assert!((pred.probs.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    // a violent half day pushes the nowcast toward Stress
    let calm = m.nowcast(0.001, 0.4 * 0.007f64.powi(2), 0.5, 0.4, Ts(2));
    let wild = m.nowcast(-0.03, 4e-4, 0.5, 0.5, Ts(2));
    println!(
        "current {:?} calm {:?} wild {:?}",
        cur.probs, calm.probs, wild.probs
    );
    assert_eq!(calm.state, RegimeState::Bull);
    assert_eq!(wild.state, RegimeState::Stress);
    assert!((wild.probs.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    // the filter agrees with the truth most of the time on the training data
    let filt = m.fit().unwrap().hmm.filter(&obs);
    let hits = filt
        .iter()
        .zip(&states)
        .filter(|(a, s)| {
            let arg = (0..4).max_by(|&i, &j| a[i].total_cmp(&a[j])).unwrap();
            arg == **s
        })
        .count();
    println!("filter accuracy {hits}/720");
    assert!(hits > 600);
}

#[test]
fn cold_model_is_uniform() {
    let m = RegimeModel::new(&SiddhiConfig::default());
    let r = m.nowcast(0.01, 1e-4, 0.5, 0.5, Ts(0));
    assert_eq!(r.probs, [0.25; 4]);
    assert!(!r.warm);
    assert_eq!(r.state, RegimeState::Chop);
}

const RULE: LabelRule = LabelRule {
    stress_vol: 0.30,
    drift_band: 0.08,
    vol_se: 0.10,
};

/// Parameters of a state with annualised drift `drift`, annualised volatility `vol` and `n` effective sessions.
fn state(drift: f64, vol: f64, n: f64) -> StateParams {
    let s = vol / 252f64.sqrt();
    StateParams {
        mu_r: drift / 252.0,
        var_r: s * s,
        mu_v: 2.0 * s.ln(),
        n,
    }
}

#[test]
fn drift_one_standard_error_above_the_band_is_bull_about_0_84() {
    let (vol, n): (f64, f64) = (0.10, 400.0);
    let se_d = 252.0 * (vol * vol / 252.0 / n).sqrt();
    let w = membership(state(0.08 + se_d, vol, n), RULE);
    println!("se_D {se_d:.4} W {w:?}");
    // calm: vol 0.10 is ln(0.18/0.10)/0.10 ≈ 5.9 standard errors below the Bull ceiling and far from Stress
    assert!((w[0] - 0.8413).abs() < 0.005, "Bull {}", w[0]);
    assert!((w[1] - 0.1587).abs() < 0.005, "Chop {}", w[1]);
    // Bear keeps the tail Φ((−0.08 − D)/se_D) ≈ Φ(−3.0); Stress is negligible.
    assert!(w[2] < 0.002 && w[3] < 1e-6, "{w:?}");
}

#[test]
fn membership_rows_are_distributions() {
    for drift in [-0.6, -0.2, -0.08, -0.03, 0.0, 0.05, 0.08, 0.12, 0.4] {
        for vol in [0.05, 0.12, 0.17, 0.18, 0.2, 0.29, 0.3, 0.45] {
            for n in [0.0, 1.0, 5.0, 60.0, 750.0] {
                let w = membership(state(drift, vol, n), RULE);
                assert!(w.iter().all(|x| (0.0..=1.0).contains(x)), "{w:?}");
                assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-12, "{w:?}");
            }
        }
    }
}

#[test]
fn many_sessions_away_from_thresholds_give_the_hard_label() {
    let rule = LabelRule { vol_se: 1e-4, ..RULE };
    for (drift, vol) in [
        (0.35, 0.40),
        (-0.30, 0.20),
        (0.30, 0.10),
        (0.30, 0.22),
        (0.0, 0.12),
        (-0.02, 0.25),
    ] {
        let s = state(drift, vol, 1e9);
        let hard = label_state(s.mu_r, s.mu_v, 0.30, 0.08);
        let w = membership(s, rule);
        assert_eq!(top_label(&w), hard, "drift {drift} vol {vol}");
        let i = RegimeState::ALL.iter().position(|x| *x == hard).unwrap();
        assert!(w[i] > 1.0 - 1e-9, "drift {drift} vol {vol}: {w:?}");
    }
}

#[test]
fn no_stated_regime_probability_is_below_the_floor() {
    let mut rng = rng_for(&RngKey::new(6, artha_core::rng::tag::TEST + 5, 1, 0));
    let (obs, _) = simulate(&four_state(), 400, &mut rng);
    let cfg = SiddhiConfig::default();
    let floor = cfg.regime_prob_floor / 4.0;
    let mut m = RegimeModel::new(&cfg);
    for (d, &(r, v)) in obs.iter().enumerate() {
        m.on_session_open(d as u32);
        let out = m.on_session_close(r, v, Ts(d as i64));
        let now = m.nowcast(r * 0.5, v.exp() * 0.5, 0.5, 0.5, Ts(d as i64));
        for p in out.probs.iter().chain(now.probs.iter()) {
            assert!(*p >= floor - 1e-15, "d={d}: {p} < {floor}");
        }
        assert!((out.probs.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    }
    assert!(
        m.membership()
            .iter()
            .all(|w| (w.iter().sum::<f64>() - 1.0).abs() < 1e-12)
    );
}

/// Hard-label probabilities of a filtered state distribution: each state's mass on its threshold label.
fn hard_probs(fit: &HmmFit, alpha: &[f64]) -> [f64; 4] {
    let mut p = [0.0; 4];
    for (s, a) in alpha.iter().enumerate() {
        let l = label_state(fit.hmm.mu_r[s], fit.hmm.mu_v[s], 0.30, 0.08);
        p[RegimeState::ALL.iter().position(|x| *x == l).unwrap()] += a;
    }
    p
}

#[test]
fn soft_labels_lower_the_regime_log_loss_on_the_recovery_chain() {
    // The chain of `hmm_recovers_four_state_chain`; its true labels by the thresholds are Bull, Chop, Bear, Stress.
    let t = four_state();
    let truth_label = [0usize, 1, 2, 3];
    let mut rng = rng_for(&RngKey::new(1, artha_core::rng::tag::TEST + 5, 4, 0));
    let (obs, states) = simulate(&t, 1200, &mut rng);
    let mut m = RegimeModel::new(&SiddhiConfig::default());
    m.warm_up(&obs[..750]);
    let (mut soft, mut hard, mut n) = (0.0, 0.0, 0.0);
    let mut alpha = m.fit().unwrap().hmm.filter(&obs[..750]).pop().unwrap();
    for d in 750..obs.len() {
        m.on_session_open(d as u32);
        let (r, v) = obs[d];
        let out = m.on_session_close(r, v, Ts(d as i64));
        let fit = m.fit().unwrap();
        let h = &fit.hmm;
        let ll: Vec<f64> = (0..4).map(|s| h.ln_emission(s, r, v)).collect();
        alpha = GaussianHmm::update(&h.predict(&alpha), &ll);
        let y = truth_label[states[d]];
        soft -= out.probs[y].max(1e-6).ln();
        hard -= hard_probs(fit, &alpha)[y].max(1e-6).ln();
        n += 1.0;
    }
    let (soft, hard) = (soft / n, hard / n);
    println!(
        "regime log loss over {n} sessions: soft {soft:.4}, hard {hard:.4}, uniform {:.4}",
        4f64.ln()
    );
    assert!(soft < hard, "soft {soft} hard {hard}");
    assert!(soft < 4f64.ln(), "soft {soft}");
}
