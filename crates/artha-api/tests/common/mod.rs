//! Shared helpers of the API integration tests: an in-process server on a loopback port, requests
//! through the router, and validation of every body against the generated OpenAPI document.
//! Results are on a synthetic market.
#![allow(
    dead_code,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::missing_panics_doc
)]

pub mod schema;

use artha_api::{AppState, RunDefaults, ServerOptions};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::time::{Duration, Instant};
use tower::ServiceExt;

/// An in-process server.
pub struct TestServer {
    /// Application state.
    pub state: AppState,
    /// The router (requests go through it directly).
    pub router: Router,
    /// The loopback address it also listens on (for WebSocket clients).
    pub addr: SocketAddr,
    /// The OpenAPI document.
    pub doc: Value,
    /// Data directory (removed on drop).
    pub dir: tempfile::TempDir,
    /// `(method, template)` of every operation answered with a success status.
    pub covered: std::sync::Mutex<std::collections::BTreeSet<(String, String)>>,
}

/// Starts a server with default options; `tune` may change them.
pub async fn start_with(tune: impl FnOnce(&mut ServerOptions)) -> TestServer {
    let dir = tempfile::tempdir().unwrap();
    let mut opts = ServerOptions::new(dir.path());
    opts.backtest_workers = 2;
    opts.cases_dir = dir.path().join("cases");
    tune(&mut opts);
    let state = AppState::new(opts, RunDefaults::default()).unwrap();
    let router = artha_api::router(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = router.clone();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let doc: Value = serde_json::from_str(&artha_api::openapi::document()).unwrap();
    TestServer {
        state,
        router,
        addr,
        doc,
        dir,
        covered: std::sync::Mutex::default(),
    }
}

/// Starts a server with default options.
pub async fn start() -> TestServer {
    start_with(|_| {}).await
}

impl TestServer {
    /// Sends a request; returns the status and the JSON body (`null` when empty).
    pub async fn call(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut req = Request::builder().method(method).uri(path);
        let body = match body {
            Some(b) => {
                req = req.header("content-type", "application/json");
                Body::from(b.to_string())
            }
            None => Body::empty(),
        };
        let res = self
            .router
            .clone()
            .oneshot(req.body(body).unwrap())
            .await
            .unwrap();
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), 64 << 20).await.unwrap();
        let v = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(Value::Null)
        };
        (status, v)
    }

    /// The response schema of `method template` for `status` (falls back to `default`).
    pub fn response_schema(&self, method: &Method, template: &str, status: StatusCode) -> Value {
        let op = &self.doc["paths"][template][method.as_str().to_lowercase()];
        assert!(
            op.is_object(),
            "no operation {method} {template} in the OpenAPI document"
        );
        let responses = &op["responses"];
        let r = responses
            .get(status.as_u16().to_string())
            .or_else(|| responses.get("default"))
            .unwrap_or_else(|| panic!("{method} {template}: no response for {status}"));
        r["content"]["application/json"]["schema"].clone()
    }

    /// Calls `path` (an instance of `template`), expects `expect`, validates the body; returns it.
    pub async fn check(
        &self,
        method: Method,
        template: &str,
        path: &str,
        body: Option<Value>,
        expect: StatusCode,
    ) -> Value {
        let (status, v) = self.call(method.clone(), path, body).await;
        assert_eq!(status, expect, "{method} {path}: {v}");
        let schema = self.response_schema(&method, template, status);
        if let Err(e) = schema::validate(&self.doc, &schema, &v) {
            panic!(
                "{method} {path} ({status}) does not validate: {e}\nbody: {}",
                truncate(&v)
            );
        }
        if status.is_success() {
            self.covered
                .lock()
                .unwrap()
                .insert((method.as_str().to_lowercase(), template.to_owned()));
        }
        if status.is_success() && template != "/api/v1/openapi.json" {
            assert_eq!(v["meta"]["synthetic"], json!(true), "{path}: meta.synthetic");
        }
        v
    }

    /// `GET` that must succeed and validate.
    pub async fn get_ok(&self, template: &str, path: &str) -> Value {
        self.check(Method::GET, template, path, None, StatusCode::OK)
            .await
    }

    /// Polls `GET path` until `pred` holds on its `data` (panics after `secs`).
    pub async fn wait_for(&self, path: &str, secs: u64, pred: impl Fn(&Value) -> bool) -> Value {
        let t0 = Instant::now();
        loop {
            let (s, v) = self.call(Method::GET, path, None).await;
            if s == StatusCode::OK && pred(&v["data"]) {
                return v["data"].clone();
            }
            assert!(
                t0.elapsed() < Duration::from_secs(secs),
                "timed out waiting on {path}: {v}"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Creates a paper run; returns its id.
    pub async fn create_paper(&self, body: Value) -> String {
        let v = self
            .check(
                Method::POST,
                "/api/v1/runs",
                "/api/v1/runs",
                Some(body),
                StatusCode::CREATED,
            )
            .await;
        v["data"]["config"]["id"].as_str().unwrap().to_owned()
    }

    /// Sends a clock command; expects `202`.
    pub async fn clock(&self, run: &str, body: Value) {
        let path = format!("/api/v1/runs/{run}/clock");
        self.check(
            Method::POST,
            "/api/v1/runs/{run_id}/clock",
            &path,
            Some(body),
            StatusCode::ACCEPTED,
        )
        .await;
    }
}

impl TestServer {
    /// Operations of the document never answered with a success status.
    pub fn uncovered(&self) -> Vec<String> {
        let covered = self.covered.lock().unwrap();
        let mut out = Vec::new();
        for (path, ops) in self.doc["paths"].as_object().unwrap() {
            for method in ops.as_object().unwrap().keys() {
                if !covered.contains(&(method.clone(), path.clone())) {
                    out.push(format!("{} {path}", method.to_uppercase()));
                }
            }
        }
        out
    }
}

/// A paper run body: `seed`, `universe` symbols, `sessions` sessions, with trend-up days forced on every
/// symbol but the benchmark and the edge floor lowered, so the cold-start run proposes and trades.
pub fn trading_run(seed: u64, universe: u32, sessions: u32) -> Value {
    let mut scripts = Vec::new();
    for sym in 1..universe {
        for d in 0..sessions {
            scripts.push(json!({ "type": "force", "symbol": sym, "day_offset": d, "episode": null, "day_type": "trend_up" }));
        }
    }
    // Five burn-in sessions, as before WP-47 made the default 20: these tests need the forced trend-up day to
    // propose plans, and after 20 learning sessions on 12 symbols seed 5's single forced day proposes none
    // (the day-type prior has learned the unforced days). Burn-in itself is tested in artha-engine.
    json!({
        "mode": "paper", "seed": seed, "sessions": sessions, "label": "test", "burn_in_sessions": 5,
        "market": { "universe_size": universe, "scripts": scripts },
        "strategies": { "min_edge_r": -2.0 }
    })
}

fn truncate(v: &Value) -> String {
    let s = v.to_string();
    if s.len() > 2000 {
        format!("{}…", &s[..2000])
    } else {
        s
    }
}
