//! Property 12 of docs/13 §2 for this crate's probability vectors: outcome probabilities and regime
//! probabilities sum to 1 within 1e-9 and have no negative entry.
#![allow(clippy::unwrap_used)]

use artha_core::config::siddhi::SiddhiConfig;
use artha_core::plan::Side;
use artha_core::time::Ts;
use proptest::prelude::*;
use siddhi_models::{
    DriftInput, OutcomeRequest, RegimeModel, RngKey, Shocks, VolInput, prior_seasonal, simulate_outcome,
};

fn valid(v: &[f64]) -> bool {
    (v.iter().sum::<f64>() - 1.0).abs() < 1e-9 && v.iter().all(|p| *p >= 0.0)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn outcome_probabilities_are_a_distribution(
        long in any::<bool>(),
        stop_frac in 0.002f64..0.05,
        r_mult in 0.5f64..4.0,
        minute in 0u16..390,
        horizon in 1u32..400,
        sigma_day in 0.005f64..0.08,
        drift in -0.5f64..0.5,
        seed in any::<u64>(),
    ) {
        let seasonal = prior_seasonal();
        let path = vec![drift; 78];
        let e = 20.0;
        let (stop, target) = if long {
            (e * (1.0 - stop_frac), e * (1.0 + r_mult * stop_frac))
        } else {
            (e * (1.0 + stop_frac), e * (1.0 - r_mult * stop_frac))
        };
        let req = OutcomeRequest {
            side: if long { Side::Long } else { Side::Short },
            entry: e,
            stop,
            target,
            horizon_min: horizon,
            minute,
            vol: VolInput::Seasonal { sigma2_day: sigma_day * sigma_day, seasonal: &seasonal },
            drift: DriftInput::Posterior { path_5m: &path, sigma_day, shrink: 0.5, cap: 0.75 },
            shocks: Shocks::StudentT(5.0),
            pairs: 128,
            stop_slip_r: 0.02,
            entry_stage: None,
        };
        let r = simulate_outcome(&req, &RngKey::new(seed, artha_core::rng::tag::OUTCOME, 1, 2)).unwrap();
        prop_assert!(valid(&[r.p_target, r.p_stop, r.p_timeout]), "{r:?}");
        prop_assert!(r.r_quantiles.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn regime_probabilities_are_a_distribution(
        obs in proptest::collection::vec((-0.05f64..0.05, -12.0f64..-6.0), 130..160),
        ret in -0.1f64..0.1,
        rv in 0.0f64..0.01,
        frac in 0.0f64..1.0,
    ) {
        let mut m = RegimeModel::new(&SiddhiConfig::default());
        m.warm_up(&obs);
        let r = m.on_session_close(ret, rv.max(1e-8).ln(), Ts(1));
        prop_assert!(valid(&r.probs), "{r:?}");
        let n = m.nowcast(ret, rv, frac, frac, Ts(2));
        prop_assert!(valid(&n.probs), "{n:?}");
    }
}
