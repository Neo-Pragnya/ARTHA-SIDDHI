//! Shared helpers of the engine's integration tests. Results are on a synthetic market.
#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

use artha_core::events::OutputEvent;
use artha_core::ids::RunId;
use artha_core::run::RunConfig;
use std::collections::BTreeMap;

/// The sample run configuration with `seed`, `universe` symbols and `sessions` sessions, without
/// burn-in (tests that need it use [`with_burn_in`]).
pub fn config(seed: u64, universe: u32, sessions: u32) -> RunConfig {
    let mut cfg = artha_core::samples::run_config();
    cfg.id = RunId::from_u64(seed);
    cfg.seed = seed;
    cfg.market.universe_size = universe;
    cfg.sessions = sessions;
    cfg.burn_in_sessions = 0;
    cfg.with_hash().expect("hashable")
}

/// `cfg` with `n` burn-in sessions.
pub fn with_burn_in(mut cfg: RunConfig, n: u32) -> RunConfig {
    cfg.burn_in_sessions = n;
    cfg.with_hash().expect("hashable")
}

/// Count of output events by kind.
pub fn kinds(evs: &[OutputEvent]) -> BTreeMap<&'static str, usize> {
    let mut m = BTreeMap::new();
    for e in evs {
        *m.entry(e.body.kind()).or_insert(0) += 1;
    }
    m
}

/// `config` with a trend-up day forced on symbols 1.. for every session and the edge floor lowered
/// to −2 R, so that the cold-start calibrator gets resolved plans (see the engine README: with the
/// default rules a fresh run proposes no plan until calibration cases exist).
pub fn trading_config(seed: u64, universe: u32, sessions: u32) -> RunConfig {
    forced_trend_config(seed, universe, sessions)
}

/// `config` with a trend-up day forced on symbols 1.. for every session and `min_edge_r = −2`.
pub fn forced_trend_config(seed: u64, universe: u32, sessions: u32) -> RunConfig {
    use artha_core::config::Script;
    use artha_core::ids::SymbolId;
    use artha_core::inference::PatternKind;
    let mut cfg = config(seed, universe, sessions);
    for sym in 1..universe {
        for d in 0..sessions {
            cfg.market.scripts.push(Script::Force {
                symbol: SymbolId(sym),
                day_offset: d,
                episode: None,
                day_type: Some(PatternKind::TrendUp),
            });
        }
    }
    cfg.strategies.min_edge_r = -2.0;
    cfg.with_hash().expect("hashable")
}

/// [`forced_trend_config`] under the `exercise` preset (edge floor −1 instead of −2, fixed-fraction
/// sizing) with `burn_in` burn-in sessions. Setups are rare on the default market (a 50-symbol,
/// 3-session run of seed 7 has none), so the forced trend days stay; the preset replaces the −2 floor.
pub fn exercise_config(seed: u64, universe: u32, sessions: u32, burn_in: u32) -> RunConfig {
    let mut cfg = forced_trend_config(seed, universe, sessions);
    artha_core::run::Preset::Exercise.apply(&mut cfg.strategies, &mut cfg.policy);
    cfg.label = Some(artha_core::run::Preset::Exercise.label(cfg.label.as_deref()));
    cfg.burn_in_sessions = burn_in;
    cfg.with_hash().expect("hashable")
}
