//! Clock control acceptance: steps, paced play, pause, unpaced play to completion, and refusal after the
//! run ends. Results are on a synthetic market.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use std::time::Duration;

fn minutes(v: &Value) -> i64 {
    chrono::DateTime::parse_from_rfc3339(v["now"].as_str().expect("clock.now"))
        .unwrap()
        .timestamp()
        / 60
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn clock_steps_plays_pauses_and_finishes() {
    let s = common::start().await;
    let run = s
        .create_paper(
            json!({ "mode": "paper", "seed": 21, "sessions": 2, "market": { "universe_size": 10 } }),
        )
        .await;
    let path = format!("/api/v1/runs/{run}/clock");
    let start = s.wait_for(&path, 30, |c| c["paused"] == json!(true)).await;
    assert_eq!(start["sessions"], json!(2));

    // Steps: one minute at a time, queued in order.
    s.clock(&run, json!({ "action": "step", "step": "minute" })).await;
    let c0 = s
        .wait_for(&path, 30, |c| c["now"].is_string() && c["now"] != start["now"])
        .await;
    let m0 = minutes(&c0);
    for _ in 0..3 {
        s.clock(&run, json!({ "action": "step", "step": "minute" })).await;
    }
    let c1 = s.wait_for(&path, 30, |c| minutes(c) >= m0 + 3).await;
    assert_eq!(minutes(&c1), m0 + 3, "three minute steps move three minutes");
    assert_eq!(c1["paused"], json!(true));
    s.clock(&run, json!({ "action": "step", "step": "scan" })).await;
    let c2 = s.wait_for(&path, 30, |c| minutes(c) > m0 + 3).await;

    // Play at 600x: about ten virtual minutes per wall second.
    s.clock(&run, json!({ "action": "play", "speed": 600 })).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    s.clock(&run, json!({ "action": "pause" })).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let c3 = s.wait_for(&path, 30, |c| c["paused"] == json!(true)).await;
    assert_eq!(c3["speed"], json!(600));
    let moved = minutes(&c3) - minutes(&c2);
    assert!(
        (10..=32).contains(&moved),
        "2 s at 600x moved {moved} virtual minutes"
    );

    // Paused: the clock holds.
    tokio::time::sleep(Duration::from_millis(700)).await;
    let c4 = s.get_ok("/api/v1/runs/{run_id}/clock", &path).await;
    assert_eq!(c4["data"]["now"], c3["now"], "a paused clock does not move");

    // Unpaced: the run plays to the end; then the clock refuses commands.
    s.clock(&run, json!({ "action": "play", "speed": 0 })).await;
    let done = s
        .wait_for(&path, 300, |c| c["status"] == json!("completed"))
        .await;
    assert_eq!(done["sessions_done"], json!(2));
    let (status, _) = s
        .call(Method::POST, &path, Some(json!({ "action": "play" })))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
}
