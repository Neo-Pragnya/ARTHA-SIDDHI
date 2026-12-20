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

/// WP-46a: an abstention of row 1 of docs/08 §3 (`not_warm`, `stale_data`, `halted`), emitted since
/// WP-46a for candidates the screener rejected for a data reason. Earlier code never emitted one, so
/// these events are skipped before hashing, the `seq` of every later event is moved back by the
/// number skipped, and their codes are dropped from the session summaries' abstention counts. With that, the WP-46a code gives the pins below exactly: seeds 7 and 23 have no such
/// event, seed 11 has one (`halted`), and nothing else in any stream
/// changed (measured by diffing the stripped streams of the code before and after the fix).
fn is_row_one_abstention(v: &Value) -> bool {
    let body = v.get("body").unwrap_or(v);
    body.get("type").and_then(Value::as_str) == Some("abstained")
        && matches!(
            body.get("code").and_then(Value::as_str),
            Some("not_warm" | "stale_data" | "halted")
        )
}

/// The digest of a run's output stream with the additive `null` fields dropped.
fn pinned_hash(cfg: &RunConfig) -> (String, u64) {
    let mut sha = Sha256::new();
    let mut n = 0u64;
    let mut skipped = 0u64;
    run_backtest_with(cfg, |evs| {
        for e in evs {
            let mut v = serde_json::to_value(e).expect("json");
            if is_row_one_abstention(&v) {
                skipped += 1;
                continue;
            }
            if let Some(seq) = v.get("seq").and_then(Value::as_u64) {
                v["seq"] = serde_json::json!(seq - skipped);
            }
            if let Some(a) = v
                .pointer_mut("/body/summary/abstentions")
                .and_then(Value::as_array_mut)
            {
                a.retain(|x| {
                    !matches!(
                        x.get("code").and_then(Value::as_str),
                        Some("not_warm" | "stale_data" | "halted")
                    )
                });
            }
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
/// pins from WP-47 Part 3 on: 7 → d49577e9… (6940), 11 → 4a65a04e… (7094), 23 → 4485a1bd… (7019).
///
/// WP-47 Part 1 (the level correction below 20 pooled cases, and its three evidence items on the plan) then
/// changed the stated probabilities of seeds 7 and 23. With the correction and its evidence switched off (a
/// local change, not committed) the Part 1 code gave the Part 3 pins exactly; with them on it gives the values
/// below (seed 11 has no uncalibrated plan with a case behind it, so its digest is unchanged).
const PINNED: [(u64, &str, u64); 3] = [
    (
        7,
        "2538596f6699df0d725fe095044ee3c57f2cee2e981e8a6a2fc2ab970e990e43",
        6940,
    ),
    (
        11,
        "4a65a04e976ec9916377218bd9c6a1a3893c4b5b967ba61cee5b46a939600ac7",
        7094,
    ),
    (
        23,
        "aea742e8a114a78e946384913982b962dea5c105f42aeb51c9c0445c378d3d95",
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
