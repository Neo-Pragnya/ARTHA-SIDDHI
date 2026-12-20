//! Shadow plans and burn-in are purely additive (WP-32 test 2): with `shadow_enabled = false` and
//! `burn_in_sessions = 0` a run reproduces the output of the code before they existed, for the
//! determinism seeds. Results are on a synthetic market.
//!
//! The pinned digests were computed by this file's `pinned_hash` on the code without shadow plans and
//! burn-in (same market model). Fields added with them that are `null` in such a run (`Abstention.plan`,
//! `TradePlan.shadow_reason`) are dropped before hashing, so the comparison is byte-exact on everything else.
//!
//! WP-33 added fields of the same kind, dropped the same way: `client_ref` (`null` without manual
//! orders) and `PortfolioSnapshot.pending_settlements` (a view of the ledger entries already in the
//! stream). It also restated the `DailyLossLimit` check as a positive loss against a positive limit
//! (docs/09 §5): `value` and `limit` are the exact negatives of the earlier ones, so they are negated back
//! before hashing (`-x + 0.0`, which also maps `-0.0` to the earlier `0.0`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use artha_core::run::RunConfig;
use artha_engine::run_backtest_with;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Removes object keys named `plan`, `shadow_reason` or `client_ref` whose value is `null` and every
/// `pending_settlements` key, and restates `daily_loss_limit` checks in the earlier sign, at any depth.
fn strip(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.retain(|k, x| {
                !((k == "plan" || k == "shadow_reason" || k == "client_ref") && x.is_null())
                    && k != "pending_settlements"
            });
            if m.get("code").and_then(Value::as_str) == Some("daily_loss_limit") {
                for key in ["value", "limit"] {
                    if let Some(x) = m.get(key).and_then(Value::as_f64) {
                        m.insert(key.to_owned(), serde_json::json!(-x + 0.0));
                    }
                }
            }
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
    cfg.burn_in_sessions = 0;
    cfg.with_hash().expect("hash")
}

/// `(seed, digest, events)` measured on the code before shadow plans and burn-in (commit 9508543)
/// with the market model 2 change (Bull loading, Range pull, 22 sessions of minute history)
/// cherry-picked onto it, so that only shadow plans and burn-in differ. The Student-t table fix (no
/// `sin_cos`, so debug and release builds agree) was applied on both sides; the digests are the same in
/// debug and release.
const PINNED: [(u64, &str, u64); 3] = [
    (
        7,
        "78170d08f37c75a8d5ce07e4d01a5ba94054878a62b509e032f573f139826900",
        6964,
    ),
    (
        11,
        "4bea1ae6330242be33b57785257cccfd72611928b565e5c92f0157384bf65b93",
        7094,
    ),
    (
        23,
        "4248092dd16ebab911a60d505a60313ea1ff138a2c13784b88ed4f95b09a38e4",
        7061,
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
