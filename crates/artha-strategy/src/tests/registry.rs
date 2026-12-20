//! The registry, the parameter names and `config/strategies.toml`.

use super::*;
use crate::playbooks::{PLAYBOOK_IDS, param_names};
use crate::{Registry, UNAVAILABLE};

fn ids<'a>(it: impl Iterator<Item = &'a dyn crate::Strategy>) -> Vec<&'static str> {
    it.map(super::super::context::Strategy::id).collect()
}

#[test]
fn default_parameter_names_match_the_playbooks_exactly() {
    let cfg = StrategiesConfig::default();
    let configured: Vec<&str> = cfg.strategies.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(configured, PLAYBOOK_IDS);
    for sc in &cfg.strategies {
        let mut want: Vec<&str> = param_names(&sc.id).unwrap().to_vec();
        want.sort_unstable();
        let have: Vec<&str> = sc.params.keys().map(String::as_str).collect();
        assert_eq!(have, want, "{}", sc.id);
    }
}

#[test]
fn shipped_toml_equals_the_core_defaults_and_builds() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/strategies.toml");
    let text = std::fs::read_to_string(path).unwrap();
    let cfg: StrategiesConfig = toml::from_str(&text).unwrap();
    assert_eq!(cfg, StrategiesConfig::default());
    let reg = Registry::from_config(&cfg).unwrap();
    assert_eq!(reg.entries().len(), 6);
    assert!(reg.entries().iter().all(|e| e.strategy.version() == 1));
}

#[test]
fn eligible_follows_buckets_and_enabled_flags() {
    let mut reg = Registry::from_config(&StrategiesConfig::default()).unwrap();
    assert_eq!(ids(reg.eligible(Some(BucketId::Open))), vec!["orb_long"]);
    assert_eq!(
        ids(reg.eligible(Some(BucketId::LateMorning))),
        vec!["vwap_pullback_long", "plunge_reclaim_long"]
    );
    assert!(
        ids(reg.eligible(Some(BucketId::Midday))).is_empty(),
        "range reversion ships disabled"
    );
    assert_eq!(
        ids(reg.eligible(Some(BucketId::Afternoon))),
        vec!["vwap_pullback_long", "range_break_long"]
    );
    assert_eq!(
        ids(reg.eligible(Some(BucketId::PowerHour))),
        vec!["power_hour_long"]
    );
    for b in [BucketId::Premarket, BucketId::Observation, BucketId::Overnight] {
        assert!(ids(reg.eligible(Some(b))).is_empty(), "{b:?}");
    }
    assert_eq!(ids(reg.eligible(None)), [] as [&str; 0]);
    reg.set_enabled("range_revert_long", true).unwrap();
    assert_eq!(
        ids(reg.eligible(Some(BucketId::Midday))),
        vec!["range_revert_long"]
    );
    reg.set_enabled("orb_long", false).unwrap();
    assert_eq!(ids(reg.eligible(Some(BucketId::Open))), [] as [&str; 0]);
    assert!(reg.get("orb_long").is_some());
    assert!(matches!(
        reg.set_enabled("nope", true),
        Err(CoreError::NotFound(_))
    ));
    assert_eq!(reg.unavailable(), &UNAVAILABLE);
}

#[test]
fn bad_configurations_are_refused() {
    let base = StrategiesConfig::default();
    let invalid =
        |cfg: &StrategiesConfig| matches!(Registry::from_config(cfg), Err(CoreError::InvalidConfig(_)));

    let mut missing = base.clone();
    missing.strategies[0].params.remove("min_rvol");
    assert!(invalid(&missing));
    let mut unknown = base.clone();
    unknown.strategies[0].params.insert("min_rvl".into(), 1.5);
    assert!(invalid(&unknown));
    let mut nan = base.clone();
    nan.strategies[1].params.insert("stop_atr".into(), f64::NAN);
    assert!(invalid(&nan));
    let mut dup = base.clone();
    dup.strategies.push(dup.strategies[0].clone());
    assert!(invalid(&dup));
    let mut alien = base.clone();
    alien.strategies[0].id = "moon_long".into();
    assert!(invalid(&alien));
    let mut later = base.clone();
    later.strategies[0].id = "premarket_gap_long".into();
    assert!(invalid(&later));
    let mut be = base.clone();
    be.strategies[0].breakeven_at_r = Some(-1.0);
    assert!(invalid(&be));

    let mut subset = base.clone();
    subset.strategies.truncate(2);
    subset.strategies[0].breakeven_at_r = Some(1.0);
    let reg = Registry::from_config(&subset).unwrap();
    assert_eq!(reg.entries().len(), 2);
    assert_eq!(reg.entry("orb_long").unwrap().breakeven_at_r, Some(1.0));
}

#[test]
fn parameters_change_behaviour() {
    let mut cfg = StrategiesConfig::default();
    cfg.strategies[0].params.insert("target_r".into(), 3.0);
    let reg = Registry::from_config(&cfg).unwrap();
    let f = orb();
    let crate::Proposal::Plan(d) = reg.get("orb_long").unwrap().propose(&f.ctx()) else {
        panic!("plan")
    };
    assert_eq!(d.targets[0].px, 51.54); // 50.01 + 3 × 0.51
}
