//! Backtest methods (WP-46, docs/11 §4.4): `--set`, `--strategies`, `--sweep` trial counting,
//! the paired comparison and exact reproduction. Results are on a synthetic market.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

use artha_api::backtest::{BacktestPlan, compare_reports, report_id, reproduce, run_report, run_sweep};
use artha_api::methods::{self, Set};
use artha_api::state::RunOverrides;
use artha_api::{RunDefaults, StoreHandle};
use artha_core::config::MarketPreset;
use artha_core::ids::RunId;
use artha_core::run::{Preset, RunConfig, RunMode};
use serde_json::json;
use std::sync::atomic::AtomicU32;

fn overrides(sets: Vec<Set>) -> RunOverrides {
    RunOverrides {
        market: Some(json!({ "universe_size": 8 })),
        burn_in_sessions: Some(0),
        preset: Some(Preset::Exercise),
        sets,
        ..RunOverrides::default()
    }
}

fn config(seed: u64, n: u64, o: &RunOverrides, label: &str) -> RunConfig {
    RunDefaults::default()
        .config(
            RunId::from_u64(n),
            RunMode::Backtest,
            seed,
            1,
            None,
            None,
            Some(label.to_owned()),
            o,
        )
        .unwrap()
}

fn plan(n: u64, seeds: &[u64], o: &RunOverrides, label: &str) -> BacktestPlan {
    BacktestPlan {
        report_id: report_id(n << 8 | 0xff),
        label: Some(label.to_owned()),
        configs: seeds
            .iter()
            .enumerate()
            .map(|(i, s)| config(*s, n << 8 | i as u64, o, label))
            .collect(),
        keep_events: false,
    }
}

#[test]
fn set_applies_by_dotted_path_and_changes_the_hash() {
    let base = config(1, 1, &overrides(vec![]), "x");
    let set = config(
        1,
        1,
        &overrides(vec![
            methods::parse_set("policy.risk_per_trade=0.004").unwrap(),
            methods::parse_set("strategies.orb_long.target_r=2.5").unwrap(),
            methods::parse_set("strategies.orb_long.params.min_rvol=1.7").unwrap(),
            methods::parse_set("sessions=3").unwrap(),
            methods::parse_set("burn_in_sessions=1").unwrap(),
            methods::parse_set("start_day=2025-03-03").unwrap(),
        ]),
        "x",
    );
    assert!((set.policy.risk_per_trade - 0.004).abs() < 1e-15);
    let orb = set
        .strategies
        .strategies
        .iter()
        .find(|s| s.id == "orb_long")
        .unwrap();
    assert_eq!(orb.params.get("target_r"), Some(&2.5));
    assert_eq!(orb.params.get("min_rvol"), Some(&1.7));
    assert_eq!((set.sessions, set.burn_in_sessions), (3, 1));
    assert_eq!(base.sessions, 1);
    assert_eq!(set.start_day.to_string(), "2025-03-03");
    assert_ne!(base.config_hash, set.config_hash);
    // A set wins over the preset it follows (exercise sets risk_per_trade 0.0025).
    assert!((base.policy.risk_per_trade - 0.0025).abs() < 1e-15);
    // The same sets give the same hash (reproduction from seed and config hash).
    let again = config(
        1,
        99,
        &overrides(vec![
            methods::parse_set("policy.risk_per_trade=0.004").unwrap(),
            methods::parse_set("strategies.orb_long.target_r=2.5").unwrap(),
            methods::parse_set("strategies.orb_long.params.min_rvol=1.7").unwrap(),
            methods::parse_set("sessions=3").unwrap(),
            methods::parse_set("burn_in_sessions=1").unwrap(),
            methods::parse_set("start_day=2025-03-03").unwrap(),
        ]),
        "x",
    );
    assert_eq!(again.config_hash, set.config_hash);
}

#[test]
fn set_refuses_unknown_keys_with_near_matches() {
    let d = RunDefaults::default();
    let try_set = |s: &str| {
        d.config(
            RunId::from_u64(1),
            RunMode::Backtest,
            1,
            2,
            None,
            None,
            None,
            &overrides(vec![methods::parse_set(s).unwrap()]),
        )
    };
    let e = try_set("policy.risk_per_trad=0.01").unwrap_err();
    assert!(
        e.message.contains("did you mean policy.risk_per_trade"),
        "{}",
        e.message
    );
    let e = try_set("polcy.risk_per_trade=0.01").unwrap_err();
    assert!(e.message.contains("policy.risk_per_trade"), "{}", e.message);
    let e = try_set("strategies.orb_long.target_rr=2").unwrap_err();
    assert!(
        e.message.contains("strategies.orb_long.params.target_r"),
        "{}",
        e.message
    );
    assert!(try_set("seed=4").unwrap_err().message.contains("--seeds"));
    assert!(try_set("policy=1").is_err(), "a whole section needs a field");
    assert!(try_set("policy.risk_per_trade=\"high\"").is_err(), "wrong type");
    assert!(
        try_set("start_day=2031-01-02").is_err(),
        "outside the calendar table"
    );
}

#[test]
fn strategies_enables_only_the_named_playbooks() {
    let d = RunDefaults::default();
    let sets = methods::only_strategies(&d, &["orb_long".into(), "vwap_pullback_long".into()]).unwrap();
    let c = config(1, 1, &overrides(sets), "x");
    let on: Vec<&str> = c
        .strategies
        .strategies
        .iter()
        .filter(|s| s.enabled)
        .map(|s| s.id.as_str())
        .collect();
    assert_eq!(on, vec!["orb_long", "vwap_pullback_long"]);
    assert!(methods::only_strategies(&d, &["orb_lng".into()]).is_err());
}

#[test]
fn market_preset_composes_with_sets() {
    let mut o = overrides(vec![methods::parse_set("market.universe_size=10").unwrap()]);
    o.market_preset = Some(MarketPreset::Hard);
    let c = config(1, 1, &o, "x");
    assert!((c.market.drift_scale - 0.35).abs() < 1e-12);
    assert_eq!(c.market.universe_size, 10);
    // A set after the preset wins over it, and the label follows the final drift scale.
    o.sets.push(methods::parse_set("market.drift_scale=0").unwrap());
    let c = config(1, 1, &o, "x");
    assert!(c.is_null_market(), "{:?}", c.label);
}

#[test]
fn sweep_counts_every_point_as_a_trial_and_compare_pairs_by_seed() {
    let dir = tempfile::tempdir().unwrap();
    let store = StoreHandle::open(dir.path().join("artha.db")).unwrap();
    // An earlier report under the same label.
    let earlier = plan(1, &[1, 2], &overrides(vec![]), "fam");
    let r0 = run_report(&store, &earlier, 2, &AtomicU32::new(0), None).unwrap();
    assert_eq!(r0.trials, 1);
    let points =
        methods::grid(&[methods::parse_sweep("policy.risk_per_trade=0.001,0.002,0.003").unwrap()]).unwrap();
    let plans: Vec<BacktestPlan> = points
        .into_iter()
        .enumerate()
        .map(|(i, p)| plan(10 + i as u64, &[1, 2], &overrides(p), "fam"))
        .collect();
    let dones: Vec<AtomicU32> = plans.iter().map(|_| AtomicU32::new(0)).collect();
    let refs: Vec<&AtomicU32> = dones.iter().collect();
    let reports = run_sweep(&store, &plans, 2, &refs, None).unwrap();
    assert_eq!(reports.len(), 3);
    for r in &reports {
        // Three grid points plus the one earlier configuration.
        assert_eq!(r.trials, 4, "{}", r.report_id);
    }
    // A later run under the label sees all four earlier configurations.
    let later = plan(
        20,
        &[1, 2],
        &overrides(vec![methods::parse_set("policy.risk_per_trade=0.004").unwrap()]),
        "fam",
    );
    let r5 = run_report(&store, &later, 2, &AtomicU32::new(0), None).unwrap();
    assert_eq!(r5.trials, 5);
    // Rerunning a configuration already stored adds no trial.
    let r5b = run_report(
        &store,
        &plan(21, &[1, 2], &overrides(vec![]), "fam"),
        2,
        &AtomicU32::new(0),
        None,
    )
    .unwrap();
    assert_eq!(r5b.trials, 5);

    let reader = artha_store::Reader::open(dir.path().join("artha.db")).unwrap();
    let c = compare_reports(&reader, &reports[0].report_id, &reports[2].report_id, true).unwrap();
    assert!(c.paired);
    assert_eq!(c.metrics.len(), 4);
    assert_eq!(c.metrics[0].n, 2);
    assert!(c.metrics[0].per_seed.iter().all(|s| s.diff.is_some()));
    // A report with other seeds cannot be paired, but can be compared unpaired.
    let other = plan(30, &[4, 5], &overrides(vec![]), "other");
    let r6 = run_report(&store, &other, 2, &AtomicU32::new(0), None).unwrap();
    let e = compare_reports(&reader, &r0.report_id, &r6.report_id, true).unwrap_err();
    assert!(e.message.contains("different seeds"), "{}", e.message);
    assert!(compare_reports(&reader, &r0.report_id, &r6.report_id, false).is_ok());
    // A different market cannot be paired either.
    let mut hard = overrides(vec![]);
    hard.market_preset = Some(MarketPreset::Hard);
    let r7 = run_report(
        &store,
        &plan(31, &[1, 2], &hard, "hard"),
        2,
        &AtomicU32::new(0),
        None,
    )
    .unwrap();
    let e = compare_reports(&reader, &r0.report_id, &r7.report_id, true).unwrap_err();
    assert!(e.message.contains("market"), "{}", e.message);
    // Exact reproduction from the stored configuration.
    let rows = reproduce(&reader, &reports[1].report_id, 2).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.same), "{rows:?}");
}
