//! Shadow plans and burn-in are purely additive (WP-32 test 2): with `shadow_enabled = false` and
//! `burn_in_sessions = 0` a run reproduces the output of the code before they existed, for the
//! determinism seeds. Results are on a synthetic market.
//!
//! The pinned digests were computed by this file's `pinned_hash` on the code without shadow plans and
//! burn-in (same market model). Fields added with them that are `null` in such a run (`Abstention.plan`,
//! `TradePlan.shadow_reason`) are dropped before hashing, so the comparison is byte-exact on everything else.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use artha_core::run::RunConfig;
use artha_engine::run_backtest_with;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Removes object keys named `plan` or `shadow_reason` whose value is `null`, at any depth.
fn strip(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.retain(|k, x| !((k == "plan" || k == "shadow_reason") && x.is_null()));
            for x in m.values_mut() {
                strip(x);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(strip),
        _ => {}
    }
}

/// The digest of a run's output stream with the additive `null` fields dropped.
fn pinned_hash(cfg: &RunConfig) -> (String, u64) {
    let mut sha = Sha256::new();
    let mut n = 0u64;
    run_backtest_with(cfg, |evs| {
        for e in evs {
            let mut v = serde_json::to_value(e).expect("json");
            strip(&mut v);
            sha.update(serde_json::to_vec(&v).expect("bytes"));
            sha.update(b"\n");
            n += 1;
        }
    })
    .expect("run");
    (hex::encode(sha.finalize()), n)
}

/// The trading configuration of the determinism tests, without shadow plans or burn-in.
fn base(seed: u64) -> RunConfig {
    let mut cfg = common::forced_trend_config(seed, 30, 3);
    cfg.strategies.shadow_enabled = false;
    // WP-32 part 2: cfg.burn_in_sessions = 0;
    cfg.with_hash().expect("hash")
}

/// `(seed, digest, events)` measured on the code before shadow plans and burn-in.
const PINNED: [(u64, &str, u64); 3] = [
    (
        7,
        "72e044d3389fff0f0bfcae055c192106b306e59e3ae6d1d3378a502a93ebe6e5",
        6869,
    ),
    (
        11,
        "f9e36ff0f957b582892d8ea245ab52fab919bb16f4aae2e5a4c1e59da1310ba0",
        7110,
    ),
    (
        23,
        "79ca36a2c284f5356db4376d189dedff28a8c1cced18086790214034f3cef2ec",
        7232,
    ),
];

#[test]
fn shadow_off_and_no_burn_in_reproduce_the_earlier_output() {
    let got: Vec<(u64, String, u64)> = PINNED
        .iter()
        .map(|&(seed, _, _)| {
            let (h, n) = pinned_hash(&base(seed));
            println!("seed {seed}: {h} {n}");
            (seed, h, n)
        })
        .collect();
    for ((seed, want, events), (_, h, n)) in PINNED.iter().zip(&got) {
        assert_eq!((h.as_str(), *n), (*want, *events), "seed {seed}");
    }
}
