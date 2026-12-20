//! Speed independence through the run driver (docs/13 §3): the same paper run driven unpaced, and driven
//! by a mix of steps, paced play and pauses, stores the same plans, decisions, equity and evaluation.
//! Results are on a synthetic market.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::TestServer;
use serde_json::{Value, json};
use std::time::Duration;

/// Every item of a paged list endpoint, following `next_cursor`.
async fn all(s: &TestServer, path: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let sep = if path.contains('?') { '&' } else { '?' };
        let url = match &cursor {
            Some(c) => format!("{path}{sep}limit=500&cursor={c}"),
            None => format!("{path}{sep}limit=500"),
        };
        let (status, v) = s.call(axum::http::Method::GET, &url, None).await;
        assert!(status.is_success(), "{url}: {v}");
        out.extend(v["data"].as_array().unwrap().iter().cloned());
        match v["meta"]["next_cursor"].as_str() {
            Some(c) => cursor = Some(c.to_owned()),
            None => return out,
        }
    }
}

/// The stored record of a finished run, with run ids removed.
async fn record(s: &TestServer, run: &str) -> Value {
    let base = format!("/api/v1/runs/{run}");
    let mut v = json!({
        "plans": all(s, &format!("{base}/plans")).await,
        "decisions": all(s, &format!("{base}/decisions")).await,
        "orders": all(s, &format!("{base}/orders")).await,
        "equity": s.call(axum::http::Method::GET, &format!("{base}/portfolio/history"), None).await.1["data"],
        "evaluation": s.call(axum::http::Method::GET, &format!("{base}/evaluation"), None).await.1["data"],
    });
    strip(&mut v);
    v
}

fn strip(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.remove("run_id");
            m.values_mut().for_each(strip);
        }
        Value::Array(a) => a.iter_mut().for_each(strip),
        _ => {}
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stepping_and_pacing_do_not_change_the_run() {
    let s = common::start().await;
    let body = common::trading_run(5, 12, 1);

    let a = s.create_paper(body.clone()).await;
    s.clock(&a, json!({ "action": "play", "speed": 0 })).await;
    s.wait_for(&format!("/api/v1/runs/{a}"), 300, |i| {
        i["status"] == json!("completed")
    })
    .await;

    let b = s.create_paper(body).await;
    for _ in 0..5 {
        s.clock(&b, json!({ "action": "step", "step": "minute" })).await;
    }
    for _ in 0..3 {
        s.clock(&b, json!({ "action": "step", "step": "scan" })).await;
    }
    s.clock(&b, json!({ "action": "play", "speed": 600 })).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    s.clock(&b, json!({ "action": "pause" })).await;
    s.clock(&b, json!({ "action": "step", "step": "bucket" })).await;
    s.clock(&b, json!({ "action": "step", "step": "minute" })).await;
    s.clock(&b, json!({ "action": "play", "speed": 0 })).await;
    s.wait_for(&format!("/api/v1/runs/{b}"), 300, |i| {
        i["status"] == json!("completed")
    })
    .await;

    let ra = record(&s, &a).await;
    let rb = record(&s, &b).await;
    assert!(
        !ra["plans"].as_array().unwrap().is_empty(),
        "the run proposed plans"
    );
    assert!(
        !ra["decisions"].as_array().unwrap().is_empty(),
        "the gate decided"
    );
    for key in ["plans", "decisions", "orders", "equity", "evaluation"] {
        assert_eq!(
            ra[key], rb[key],
            "{key} differs between the unpaced and the stepped run"
        );
    }
}
