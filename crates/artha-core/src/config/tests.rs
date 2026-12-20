//! The shipped `config/*.toml` files equal the `Default` of their types, field for field.

use super::*;
use serde::{Serialize, de::DeserializeOwned};
use std::fmt::Debug;

fn check<T: DeserializeOwned + Serialize + Default + PartialEq + Debug>(name: &str, text: &str) {
    let parsed: T = toml::from_str(text).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(parsed, T::default(), "{name} differs from Default");
    // The file must list every field: compare as TOML values, not only after defaults fill gaps.
    let file: toml::Table = toml::from_str(text).unwrap();
    let default: toml::Table = toml::from_str(&toml::to_string(&T::default()).unwrap()).unwrap();
    assert_eq!(file, default, "{name} does not list exactly the default fields");
}

#[test]
fn shipped_files_equal_defaults() {
    check::<ArthaConfig>("artha.toml", include_str!("../../../../config/artha.toml"));
    check::<MarketConfig>("market.toml", include_str!("../../../../config/market.toml"));
    check::<Policy>("policy.toml", include_str!("../../../../config/policy.toml"));
    check::<StrategiesConfig>(
        "strategies.toml",
        include_str!("../../../../config/strategies.toml"),
    );
    check::<SiddhiConfig>("siddhi.toml", include_str!("../../../../config/siddhi.toml"));
    check::<ScreenerConfig>("screener.toml", include_str!("../../../../config/screener.toml"));
}

#[test]
fn unknown_keys_are_refused() {
    assert!(toml::from_str::<SiddhiConfig>("ewma_lamda = 0.9").is_err());
    let partial: SiddhiConfig = toml::from_str("ewma_lambda = 0.9").unwrap();
    assert_eq!(partial.ewma_lambda, 0.9);
    assert_eq!(partial.har_weight, SiddhiConfig::default().har_weight);
}

#[test]
fn default_policy_buckets() {
    let p = Policy::default();
    assert_eq!(p.buckets.len(), 8);
    let total: u32 = p.buckets.iter().map(|b| b.weight_num).sum();
    assert_eq!(total, 110);
    let enabled: u32 = p
        .buckets
        .iter()
        .filter(|b| b.enabled && b.entries)
        .map(|b| b.weight_num)
        .sum();
    assert_eq!(enabled, 75);
    assert!(p.buckets.iter().all(|b| b.weight_den == 110));
    let ph = p.bucket(crate::time::BucketId::PowerHour).unwrap();
    assert_eq!(ph.entry_cutoff_min, 20);
    assert!(!p.bucket(crate::time::BucketId::Observation).unwrap().entries);
    assert!(!p.bucket(crate::time::BucketId::Overnight).unwrap().enabled);
    assert!(p.bucket(crate::time::BucketId::Overnight).unwrap().wraps());
}

#[test]
fn default_strategies() {
    let s = StrategiesConfig::default();
    let ids: Vec<_> = s.strategies.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "orb_long",
            "vwap_pullback_long",
            "plunge_reclaim_long",
            "range_revert_long",
            "range_break_long",
            "power_hour_long"
        ]
    );
    assert!(!s.get("range_revert_long").unwrap().enabled);
    assert_eq!(s.get("orb_long").unwrap().param("min_p_trend_up"), Some(0.35));
}

/// Prints the default TOML of every file (`cargo test -p artha-core dump_default_toml -- --ignored --nocapture`).
#[test]
#[ignore = "generator for config/*.toml, run by hand"]
fn dump_default_toml() {
    for (name, text) in [
        ("artha", toml::to_string(&ArthaConfig::default()).unwrap()),
        ("market", toml::to_string(&MarketConfig::default()).unwrap()),
        ("policy", toml::to_string(&Policy::default()).unwrap()),
        (
            "strategies",
            toml::to_string(&StrategiesConfig::default()).unwrap(),
        ),
        ("siddhi", toml::to_string(&SiddhiConfig::default()).unwrap()),
    ] {
        println!("===== {name}\n{text}");
    }
}
