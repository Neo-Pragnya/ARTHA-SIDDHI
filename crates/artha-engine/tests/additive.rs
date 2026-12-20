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
//!
//! WP-44 changed the exit of a timed-out shadow resolution to the bid of the close (docs/10 §6), so
//! the `r` of `timeout` resolutions is dropped before hashing too; see `PINNED`. WP-44 also added the
//! per-playbook calibration offsets (docs/07 §7.2), which change the stated probabilities and so the
//! stream; the pins were re-measured for that, see `PINNED`.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use artha_core::run::RunConfig;
use artha_engine::run_backtest_with;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Removes object keys named `plan`, `shadow_reason` or `client_ref` whose value is `null`, every
/// `pending_settlements` key and the `r` of timed-out resolutions, and restates `daily_loss_limit`
/// checks in the earlier sign, at any depth.
fn strip(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.retain(|k, x| {
                !((k == "plan" || k == "shadow_reason" || k == "client_ref") && x.is_null())
                    && k != "pending_settlements"
            });
            // WP-44: a timed-out shadow resolution now sells at the bid of the close instead of
            // the close itself, so its `r` differs; nothing else in the stream does.
            if m.get("outcome").and_then(Value::as_str) == Some("timeout") {
                m.remove("r");
            }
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
///
/// WP-44 re-pinned them with the `r` of timed-out resolutions dropped (see `strip`): on `phase-1` at
/// f876171, where the unstripped digests were the earlier pins (7 → 78170d08…, 11 → 4bea1ae6…,
/// 23 → 4248092d…), the stripped digests are the values below, and the WP-44 code gives the same
/// values, so its stream differs from the earlier one only in those `r` fields. Those stripped pins were
/// 7 → 4d5eb07c… (6964 events), 11 → 7e561229… (7094), 23 → 2537294e… (7061).
///
/// The playbook offsets of WP-44 then changed the stated `P(target)` of plans whose strategy has fewer than
/// `cal_full_cases` cases, and with it sizing and the stream. With the offsets switched off in
/// `Calibrator::calibrate` (a one-line local change, not committed) the WP-44 code gave the three stripped
/// pins above exactly; with them on it gave 7 → d851a1d7… (6940), 11 → 41b721da… (7094), 23 → fb67a18b… (7019).
///
/// WP-47 Part 3 (soft regime labels, the probability floor, `siddhi.version` 2) changed the regime probabilities
/// in the stream and nothing that trades: the event counts stayed 6940, 7094 and 7019. The values below are the
/// pins from WP-47 Part 3 on; later WP-47 parts that change them say so in docs/plan/contract-changes.md.
const PINNED: [(u64, &str, u64); 3] = [
    (
        7,
        "d49577e9a3d651f7e7367ed5d55a17fd909b6f257a3f09bf447ef0a3a9ba2bac",
        6940,
    ),
    (
        11,
        "4a65a04e976ec9916377218bd9c6a1a3893c4b5b967ba61cee5b46a939600ac7",
        7094,
    ),
    (
        23,
        "4485a1bdb73e7ad51d80abe662dcda45ba5ab3ce9ebdbeffe070685c20241f48",
        7019,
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
