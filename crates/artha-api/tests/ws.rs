//! WebSocket acceptance: ordered frames per channel, recovery from a forced gap by resubscribing, and a
//! slow client dropped by the hub. Results are on a synthetic market.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::TestServer;
use futures::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::Message;

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn connect(s: &TestServer) -> Ws {
    let (ws, _) = tokio_tungstenite::connect_async(format!("ws://{}/ws", s.addr))
        .await
        .unwrap();
    ws
}

async fn send(ws: &mut Ws, v: Value) {
    ws.send(Message::Text(v.to_string().into())).await.unwrap();
}

/// The next JSON text frame, or `None` after `secs` seconds without one.
async fn next(ws: &mut Ws, secs: u64) -> Option<Value> {
    let deadline = Instant::now() + Duration::from_secs(secs);
    loop {
        let left = deadline.checked_duration_since(Instant::now())?;
        match tokio::time::timeout(left, ws.next()).await {
            Ok(Some(Ok(Message::Text(t)))) => return Some(serde_json::from_str(&t).unwrap()),
            Ok(Some(Ok(_))) => {}
            _ => return None,
        }
    }
}

/// Per-channel sequence checker: a frame repeats the last number (a snapshot) or follows it by one;
/// anything higher is a gap.
#[derive(Default)]
struct Seqs {
    last: HashMap<String, u64>,
    gaps: Vec<(String, u64, u64)>,
    kinds: HashMap<String, Vec<String>>,
}

impl Seqs {
    /// Records a channel frame; returns true when it reveals a gap.
    fn see(&mut self, f: &Value) -> bool {
        let (Some(ch), Some(seq)) = (f["ch"].as_str(), f["seq"].as_u64()) else {
            return false;
        };
        self.kinds
            .entry(ch.to_owned())
            .or_default()
            .push(f["type"].as_str().unwrap_or("").to_owned());
        let gap = match self.last.get(ch) {
            None => false,
            Some(&last) => {
                assert!(seq >= last, "{ch}: sequence went back from {last} to {seq}");
                seq > last + 1
            }
        };
        if gap {
            self.gaps.push((ch.to_owned(), self.last[ch], seq));
        }
        self.last.insert(ch.to_owned(), seq);
        gap
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn frames_are_ordered_and_a_gap_is_healed_by_resubscribing() {
    let s = common::start().await;
    let run = s
        .create_paper(
            json!({ "mode": "paper", "seed": 11, "sessions": 2, "market": { "universe_size": 12 } }),
        )
        .await;
    let symbols = s
        .call(
            axum::http::Method::GET,
            &format!("/api/v1/runs/{run}/symbols"),
            None,
        )
        .await
        .1;
    let ticker = symbols["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["is_benchmark"] == json!(false))
        .unwrap()["ticker"]
        .as_str()
        .unwrap()
        .to_owned();

    let mut ws = connect(&s).await;
    send(&mut ws, json!({ "op": "ping" })).await;
    assert_eq!(next(&mut ws, 5).await.unwrap()["type"], json!("pong"));
    send(&mut ws, json!({ "op": "subscribe", "channels": ["nope"] })).await;
    let err = next(&mut ws, 5).await.unwrap();
    assert_eq!(
        (err["type"].clone(), err["data"]["code"].clone()),
        (json!("error"), json!("unknown_channel"))
    );

    let bars = format!("bars.1m:{ticker}");
    let channels = [
        "clock",
        "portfolio",
        "quotes",
        "screener",
        "orders",
        "alerts",
        bars.as_str(),
    ];
    send(&mut ws, json!({ "op": "subscribe", "channels": channels })).await;
    let mut seqs = Seqs::default();
    let take = |f: &Value, seqs: &mut Seqs| seqs.see(f);

    // Play at 60x for a while: every channel stays in order with no gap.
    s.clock(&run, json!({ "action": "step", "step": "minute" })).await;
    s.clock(&run, json!({ "action": "play", "speed": 60 })).await;
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(4) {
        if let Some(f) = next(&mut ws, 1).await {
            assert!(!take(&f, &mut seqs), "unexpected gap: {f}");
        }
    }
    s.clock(&run, json!({ "action": "pause" })).await;
    while let Some(f) = next(&mut ws, 1).await {
        assert!(!take(&f, &mut seqs), "unexpected gap: {f}");
    }
    assert!(seqs.gaps.is_empty());
    let kinds = seqs.kinds.clone();
    let bar_frames = kinds
        .get(&bars)
        .map_or(0, |k| k.iter().filter(|t| *t == "bar").count());
    assert!(bar_frames >= 2, "bars arrived in order: {kinds:?}");
    assert!(
        kinds.get("clock").map_or(0, Vec::len) >= 3,
        "clock frames: {kinds:?}"
    );
    assert_eq!(
        kinds["orders"][0], "snapshot",
        "ids channels open with a snapshot"
    );

    // Force a gap on the clock channel; the next clock frame skips a number.
    s.state.force_gap("clock");
    s.clock(&run, json!({ "action": "step", "step": "minute" })).await;
    let gap_seq = loop {
        let f = next(&mut ws, 10).await.expect("a clock frame after the step");
        if take(&f, &mut seqs) {
            assert_eq!(f["ch"], json!("clock"));
            break f["seq"].as_u64().unwrap();
        }
    };
    // Resubscribe: the hub answers with the current state under the current number.
    send(&mut ws, json!({ "op": "subscribe", "channels": ["clock"] })).await;
    let snap = loop {
        let f = next(&mut ws, 10).await.expect("the clock snapshot");
        assert!(!take(&f, &mut seqs), "no second gap: {f}");
        if f["ch"] == json!("clock") {
            break f;
        }
    };
    assert_eq!(
        snap["seq"].as_u64().unwrap(),
        gap_seq,
        "the snapshot carries the current number"
    );
    assert!(snap["data"]["now"].is_string());
    // And the stream continues in order from there.
    s.clock(&run, json!({ "action": "step", "step": "minute" })).await;
    let after = loop {
        let f = next(&mut ws, 10)
            .await
            .expect("a clock frame after resubscribing");
        assert!(!take(&f, &mut seqs), "no gap after resubscribing: {f}");
        if f["ch"] == json!("clock") {
            break f;
        }
    };
    assert_eq!(after["seq"].as_u64().unwrap(), gap_seq + 1);
    assert_eq!(seqs.gaps.len(), 1);
    send(&mut ws, json!({ "op": "unsubscribe", "channels": channels })).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_slow_client_is_dropped() {
    let s = common::start_with(|o| o.ws_client_queue = 4).await;
    let run = s
        .create_paper(
            json!({ "mode": "paper", "seed": 12, "sessions": 2, "market": { "universe_size": 30 } }),
        )
        .await;
    let symbols = s
        .call(
            axum::http::Method::GET,
            &format!("/api/v1/runs/{run}/symbols"),
            None,
        )
        .await
        .1;
    let mut channels = vec![
        "clock".to_owned(),
        "quotes".to_owned(),
        "screener".to_owned(),
        "portfolio".to_owned(),
    ];
    for sym in symbols["data"].as_array().unwrap() {
        let t = sym["ticker"].as_str().unwrap();
        channels.push(format!("bars.1m:{t}"));
        channels.push(format!("bars.5m:{t}"));
        channels.push(format!("symbol:{t}"));
    }
    // A reader that keeps up, to show only the slow one is dropped.
    let mut fast = connect(&s).await;
    send(&mut fast, json!({ "op": "subscribe", "channels": ["clock"] })).await;
    let mut slow = connect(&s).await;
    send(&mut slow, json!({ "op": "subscribe", "channels": channels })).await;
    let reader = tokio::spawn(async move {
        let mut n = 0usize;
        while let Some(f) = next(&mut fast, 5).await {
            if f["ch"] == json!("clock") {
                n += 1;
            }
        }
        n
    });

    s.clock(&run, json!({ "action": "play", "speed": 0 })).await;
    let m = s
        .wait_for("/api/v1/metrics", 120, |m| {
            m["clients_dropped"].as_u64().unwrap_or(0) >= 1
        })
        .await;
    assert_eq!(m["clients_dropped"], json!(1), "only the slow client: {m}");

    // The slow client's socket is closed once its backlog drains.
    let t0 = Instant::now();
    let mut closed = false;
    while t0.elapsed() < Duration::from_secs(60) {
        match tokio::time::timeout(Duration::from_secs(10), slow.next()).await {
            Ok(Some(Ok(Message::Close(_))) | None | Some(Err(_))) | Err(_) => {
                closed = true;
                break;
            }
            Ok(Some(Ok(_))) => {}
        }
    }
    assert!(closed, "the dropped client's socket closed");
    let fast_frames = reader.await.unwrap();
    assert!(
        fast_frames >= 2,
        "the reader that kept up still got frames: {fast_frames}"
    );
}
