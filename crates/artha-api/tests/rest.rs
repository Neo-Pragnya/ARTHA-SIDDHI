//! Every endpoint of docs/04 against an in-process server: each body validates against the generated
//! OpenAPI document, and every operation of the document is answered with a success at least once.
//! Results are on a synthetic market.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::too_many_lines)]

mod common;

use axum::http::{Method, StatusCode};
use common::{TestServer, start, trading_run};
use serde_json::{Value, json};

const GET: Method = Method::GET;
const POST: Method = Method::POST;
const DELETE: Method = Method::DELETE;

fn r(t: &str) -> String {
    format!("/api/v1/runs/{{run_id}}{t}")
}

async fn system(s: &TestServer) {
    for p in [
        "/api/v1/health",
        "/api/v1/meta",
        "/api/v1/metrics",
        "/api/v1/config/defaults",
    ] {
        s.get_ok(p, p).await;
    }
    let doc = s.get_ok("/api/v1/openapi.json", "/api/v1/openapi.json").await;
    assert_eq!(doc, s.doc, "served contract equals the generated one");
    s.check(GET, &r(""), "/api/v1/runs/current", None, StatusCode::NOT_FOUND)
        .await;
    s.check(
        GET,
        &r(""),
        "/api/v1/runs/run_aaaaaaaaaaaa",
        None,
        StatusCode::NOT_FOUND,
    )
    .await;
    let bad = json!({ "mode": "paper", "seed": 1, "sessions": 0 });
    s.check(
        POST,
        "/api/v1/runs",
        "/api/v1/runs",
        Some(bad),
        StatusCode::UNPROCESSABLE_ENTITY,
    )
    .await;
    let bad = json!({ "mode": "paper", "seed": 1, "sessions": 1, "policy": { "no_such_key": 1 } });
    s.check(
        POST,
        "/api/v1/runs",
        "/api/v1/runs",
        Some(bad),
        StatusCode::UNPROCESSABLE_ENTITY,
    )
    .await;
}

/// Reads the market endpoints of `run` for `ticker`; returns the bars of 1m.
async fn market(s: &TestServer, run: &str, ticker: &str, live: bool) -> Vec<Value> {
    let base = format!("/api/v1/runs/{run}");
    s.get_ok(&r("/symbols"), &format!("{base}/symbols")).await;
    let found = s
        .get_ok(
            &r("/symbols"),
            &format!("{base}/symbols?query={}", ticker.to_lowercase()),
        )
        .await;
    assert!(
        found["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["ticker"] == ticker)
    );
    s.get_ok(&r("/symbols/{ticker}"), &format!("{base}/symbols/{ticker}"))
        .await;
    let sym = |p: &str| format!("/api/v1/runs/{{run_id}}/symbols/{{ticker}}{p}");
    let mut m1 = Vec::new();
    for tf in ["1m", "5m", "15m", "1d"] {
        let v = s
            .get_ok(
                &sym("/bars"),
                &format!("{base}/symbols/{ticker}/bars?tf={tf}&limit=500"),
            )
            .await;
        if tf == "1m" {
            m1 = v["data"].as_array().unwrap().clone();
        }
        let ind = s
            .get_ok(
                &sym("/indicators"),
                &format!("{base}/symbols/{ticker}/indicators?tf={tf}&limit=500"),
            )
            .await;
        assert_eq!(
            ind["data"]["ts"].as_array().unwrap().len(),
            v["data"].as_array().unwrap().len(),
            "indicators align with bars ({tf})"
        );
    }
    s.get_ok(
        &sym("/indicators"),
        &format!("{base}/symbols/{ticker}/indicators?set=vwap,rsi"),
    )
    .await;
    if live {
        s.get_ok(&sym("/features"), &format!("{base}/symbols/{ticker}/features"))
            .await;
    } else {
        s.check(
            GET,
            &sym("/features"),
            &format!("{base}/symbols/{ticker}/features"),
            None,
            StatusCode::NOT_FOUND,
        )
        .await;
    }
    s.get_ok(&sym("/catalysts"), &format!("{base}/symbols/{ticker}/catalysts"))
        .await;
    s.get_ok(&r("/halts"), &format!("{base}/halts")).await;
    s.get_ok(&r("/halts"), &format!("{base}/halts?active=true")).await;
    s.check(
        GET,
        &sym(""),
        &format!("{base}/symbols/NOPE"),
        None,
        StatusCode::NOT_FOUND,
    )
    .await;
    m1
}

async fn screener(s: &TestServer, run: &str, ticker: &str) {
    let base = format!("/api/v1/runs/{run}");
    let sc = s.get_ok(&r("/screener"), &format!("{base}/screener")).await;
    s.get_ok(&r("/screener"), &format!("{base}/screener?eligible=true&limit=5"))
        .await;
    s.get_ok(&r("/screener/history"), &format!("{base}/screener/history"))
        .await;
    s.get_ok(&r("/regime"), &format!("{base}/regime")).await;
    s.get_ok(&r("/regime/history"), &format!("{base}/regime/history"))
        .await;
    let sym = |p: &str| format!("/api/v1/runs/{{run_id}}/symbols/{{ticker}}{p}");
    // A candidate covered by the latest scan has an inference.
    let cand = sc["data"]["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["eligible"] == json!(true))
        .and_then(|c| c["ticker"].as_str())
        .unwrap_or(ticker)
        .to_owned();
    let (st, _) = s
        .call(GET.clone(), &format!("{base}/symbols/{cand}/inference"), None)
        .await;
    let expect = if st == StatusCode::OK {
        StatusCode::OK
    } else {
        StatusCode::NOT_FOUND
    };
    s.check(
        GET,
        &sym("/inference"),
        &format!("{base}/symbols/{cand}/inference"),
        None,
        expect,
    )
    .await;
    s.get_ok(
        &sym("/inference/history"),
        &format!("{base}/symbols/{cand}/inference/history"),
    )
    .await;
}

/// Reads plans, portfolio and evaluation endpoints; returns `(plan ids, order ids)`.
async fn records(s: &TestServer, run: &str) -> (Vec<u64>, Vec<u64>) {
    let base = format!("/api/v1/runs/{run}");
    let plans = s.get_ok(&r("/plans"), &format!("{base}/plans?limit=500")).await;
    let plan_ids: Vec<u64> = plans["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_u64().unwrap())
        .collect();
    s.get_ok(&r("/plans"), &format!("{base}/plans?status=proposed&limit=2"))
        .await;
    // Real plans by default; `shadow=only` and `shadow=include` (WP-32).
    let reasons = |v: &Value| -> Vec<bool> {
        v["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["shadow_reason"].is_null())
            .collect()
    };
    assert!(
        reasons(&plans).iter().all(|real| *real),
        "default lists real plans only"
    );
    let only = s
        .get_ok(&r("/plans"), &format!("{base}/plans?shadow=only&limit=500"))
        .await;
    assert!(
        reasons(&only).iter().all(|real| !*real),
        "shadow=only lists shadow plans only"
    );
    let both = s
        .get_ok(&r("/plans"), &format!("{base}/plans?shadow=include&limit=500"))
        .await;
    let n = |v: &Value| v["data"].as_array().unwrap().len();
    assert_eq!(n(&both), (n(&plans) + n(&only)).min(500));
    if let Some(id) = plan_ids.first() {
        s.get_ok(&r("/plans/{plan_id}"), &format!("{base}/plans/{id}"))
            .await;
    }
    s.check(
        GET,
        &r("/plans/{plan_id}"),
        &format!("{base}/plans/999999"),
        None,
        StatusCode::NOT_FOUND,
    )
    .await;
    s.get_ok(&r("/abstentions"), &format!("{base}/abstentions?limit=3"))
        .await;
    let ab = s
        .get_ok(&r("/abstentions"), &format!("{base}/abstentions?limit=1"))
        .await;
    if let Some(c) = ab["meta"]["next_cursor"].as_str() {
        s.get_ok(
            &r("/abstentions"),
            &format!("{base}/abstentions?limit=1&cursor={c}"),
        )
        .await;
    }
    s.get_ok(&r("/decisions"), &format!("{base}/decisions")).await;
    s.get_ok(&r("/decisions"), &format!("{base}/decisions?approved=false"))
        .await;
    s.get_ok(&r("/policy"), &format!("{base}/policy")).await;
    s.get_ok(&r("/strategies"), &format!("{base}/strategies")).await;
    s.get_ok(&r("/portfolio"), &format!("{base}/portfolio")).await;
    s.get_ok(&r("/portfolio/history"), &format!("{base}/portfolio/history"))
        .await;
    s.get_ok(
        &r("/portfolio/history"),
        &format!("{base}/portfolio/history?every=session"),
    )
    .await;
    s.get_ok(&r("/positions"), &format!("{base}/positions")).await;
    s.get_ok(&r("/ledger"), &format!("{base}/ledger")).await;
    let orders = s.get_ok(&r("/orders"), &format!("{base}/orders?limit=500")).await;
    let order_ids: Vec<u64> = orders["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["id"].as_u64().unwrap())
        .collect();
    if let Some(id) = order_ids.first() {
        s.get_ok(&r("/orders/{order_id}"), &format!("{base}/orders/{id}"))
            .await;
    }
    s.get_ok(&r("/fills"), &format!("{base}/fills")).await;
    s.get_ok(&r("/trades"), &format!("{base}/trades")).await;
    s.get_ok(&r("/evaluation"), &format!("{base}/evaluation")).await;
    for by in ["strategy", "bucket", "regime", "thesis", "exit_reason", "day"] {
        s.get_ok(
            &r("/evaluation/groups"),
            &format!("{base}/evaluation/groups?by={by}"),
        )
        .await;
    }
    s.get_ok(
        &r("/evaluation/calibration"),
        &format!("{base}/evaluation/calibration"),
    )
    .await;
    (plan_ids, order_ids)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_endpoint_validates_against_the_schema() {
    let s = start().await;
    system(&s).await;

    // A paper run of 20 symbols and 2 sessions with trend-up days forced, so it proposes and trades.
    let run = s.create_paper(trading_run(7, 20, 2)).await;
    s.check(
        POST,
        "/api/v1/runs",
        "/api/v1/runs",
        Some(trading_run(8, 5, 1)),
        StatusCode::CONFLICT,
    )
    .await;
    s.get_ok(&r(""), &format!("/api/v1/runs/{run}")).await;
    s.get_ok(&r(""), "/api/v1/runs/current").await;
    s.get_ok("/api/v1/runs", "/api/v1/runs?mode=paper").await;
    let c0 = s.get_ok(&r("/clock"), &format!("/api/v1/runs/{run}/clock")).await;
    assert_eq!(c0["data"]["paused"], json!(true));
    assert_eq!(c0["data"]["status"], json!("created"));

    // One whole session, then into the second one up to a scan.
    s.clock(&run, json!({ "action": "step", "step": "session" }))
        .await;
    let clock_path = format!("/api/v1/runs/{run}/clock");
    s.wait_for(&clock_path, 600, |c| c["sessions_done"] == json!(1))
        .await;
    for _ in 0..3 {
        s.clock(&run, json!({ "action": "step", "step": "scan" })).await;
    }
    let clock = s
        .wait_for(&clock_path, 300, |c| {
            c["session"] == json!("regular") && c["minute_of_session"].as_u64().unwrap_or(0) >= 10
        })
        .await;
    let now = clock["now"].as_str().unwrap().to_owned();

    let symbols = s
        .get_ok(&r("/symbols"), &format!("/api/v1/runs/{run}/symbols"))
        .await;
    let ticker = symbols["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["is_benchmark"] == json!(false))
        .unwrap()["ticker"]
        .as_str()
        .unwrap()
        .to_owned();
    let m1 = market(&s, &run, &ticker, true).await;
    let last = m1.last().expect("1m bars");
    let last_ts = artha_core::time::Ts::parse_rfc3339(last["ts"].as_str().unwrap()).unwrap();
    let now_ts = artha_core::time::Ts::parse_rfc3339(&now).unwrap();
    assert!(
        last_ts.plus_minutes(1) <= now_ts,
        "no bar beyond the clock: {last_ts:?} vs {now_ts:?}"
    );
    screener(&s, &run, &ticker).await;
    let (plans, _) = records(&s, &run).await;
    assert!(!plans.is_empty(), "the forced trend-up run proposed plans");

    // Truth: the closed day is readable, today is 409 unless revealed.
    let base = format!("/api/v1/runs/{run}");
    let tr = r("/truth/symbols/{ticker}");
    s.get_ok(&r("/truth/report"), &format!("{base}/truth/report"))
        .await;
    let t1 = s.get_ok(&tr, &format!("{base}/truth/symbols/{ticker}")).await;
    let today = clock["day"].as_str().unwrap().to_owned();
    assert_ne!(t1["data"]["day"].as_str().unwrap(), today);
    s.check(
        GET,
        &tr,
        &format!("{base}/truth/symbols/{ticker}?day={today}"),
        None,
        StatusCode::CONFLICT,
    )
    .await;
    s.get_ok(
        &tr,
        &format!("{base}/truth/symbols/{ticker}?day={today}&reveal=true"),
    )
    .await;
    let meta = s.get_ok("/api/v1/meta", "/api/v1/meta").await;
    assert_eq!(meta["data"]["active_run"]["truth_revealed"], json!(true));
    // The mark is stored with the run, so it is still there after a restart (read back from the store here).
    let stored = s.get_ok(&r(""), &base).await;
    assert_eq!(stored["data"]["truth_revealed"], json!(true));

    // Commands. A manual market buy (with its protective stop) goes through the gate and fills.
    let close = last["c"].as_f64().unwrap();
    let cents = |x: f64| (x * 100.0).round() / 100.0;
    let buy = json!({ "ticker": ticker, "side": "buy", "qty": 10, "kind": { "type": "market" }, "stop_px": cents(close * 0.95) });
    s.check(
        POST,
        &r("/orders"),
        &format!("{base}/orders"),
        Some(buy),
        StatusCode::ACCEPTED,
    )
    .await;
    let bad = json!({ "ticker": ticker, "side": "buy", "qty": 0, "kind": { "type": "market" } });
    s.check(
        POST,
        &r("/orders"),
        &format!("{base}/orders"),
        Some(bad),
        StatusCode::UNPROCESSABLE_ENTITY,
    )
    .await;
    // Malformed input answers with the error envelope too.
    let bad_step = json!({ "action": "step", "step": "fortnight" });
    let e = s
        .check(
            POST,
            &r("/clock"),
            &clock_path,
            Some(bad_step),
            StatusCode::UNPROCESSABLE_ENTITY,
        )
        .await;
    assert_eq!(e["error"]["code"], json!("unprocessable"), "{e}");
    let e = s
        .check(
            GET,
            &r("/orders/{order_id}"),
            &format!("{base}/orders/abc"),
            None,
            StatusCode::BAD_REQUEST,
        )
        .await;
    assert_eq!(e["error"]["code"], json!("bad_request"), "{e}");
    let e = s
        .check(
            GET,
            &r("/orders"),
            &format!("{base}/orders?limit=x"),
            None,
            StatusCode::BAD_REQUEST,
        )
        .await;
    assert_eq!(e["error"]["code"], json!("bad_request"), "{e}");
    for _ in 0..2 {
        s.clock(&run, json!({ "action": "step", "step": "minute" })).await;
    }
    let held = s
        .wait_for(&format!("{base}/positions"), 60, |d| {
            !d.as_array().unwrap().is_empty()
        })
        .await;
    assert_eq!(held[0]["qty"], json!(10), "the manual buy filled: {held}");
    // A limit far below the market stays working; cancel it.
    let px = close * 0.5;
    let order = json!({ "ticker": ticker, "side": "buy", "qty": 1, "kind": { "type": "limit", "px": cents(px) }, "stop_px": cents(px * 0.95) });
    s.check(
        POST,
        &r("/orders"),
        &format!("{base}/orders"),
        Some(order.clone()),
        StatusCode::ACCEPTED,
    )
    .await;
    s.clock(&run, json!({ "action": "step", "step": "minute" })).await;
    let working = s
        .wait_for(&format!("{base}/orders?status=new"), 60, |d| {
            !d.as_array().unwrap().is_empty()
        })
        .await;
    let manual = working[0]["id"].as_u64().unwrap();
    let ct = r("/orders/{order_id}/cancel");
    s.check(
        POST,
        &ct,
        &format!("{base}/orders/{manual}/cancel"),
        None,
        StatusCode::ACCEPTED,
    )
    .await;
    s.check(
        POST,
        &ct,
        &format!("{base}/orders/999999/cancel"),
        None,
        StatusCode::CONFLICT,
    )
    .await;
    let st = r("/strategies/{strategy_id}");
    s.check(
        POST,
        &st,
        &format!("{base}/strategies/orb_long"),
        Some(json!({ "enabled": false })),
        StatusCode::ACCEPTED,
    )
    .await;
    s.check(
        POST,
        &st,
        &format!("{base}/strategies/nope"),
        Some(json!({ "enabled": false })),
        StatusCode::NOT_FOUND,
    )
    .await;
    let cp = r("/positions/{ticker}/close");
    s.check(
        POST,
        &cp,
        &format!("{base}/positions/{ticker}/close"),
        None,
        StatusCode::ACCEPTED,
    )
    .await;
    s.check(
        POST,
        &cp,
        &format!("{base}/positions/ZMKT/close"),
        None,
        StatusCode::CONFLICT,
    )
    .await;
    for _ in 0..2 {
        s.clock(&run, json!({ "action": "step", "step": "minute" })).await;
    }
    s.wait_for(&format!("{base}/trades"), 60, |d| {
        !d.as_array().unwrap().is_empty()
    })
    .await;
    let strategies = s.get_ok(&r("/strategies"), &format!("{base}/strategies")).await;
    let orb = strategies["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == json!("orb_long"))
        .unwrap()
        .clone();
    assert_eq!(orb["enabled"], json!(false));
    let (_, orders) = records(&s, &run).await;
    assert!(
        orders.len() >= 3,
        "entry, exit and the cancelled limit: {orders:?}"
    );
    let ks = r("/kill-switch");
    s.check(
        POST,
        &ks,
        &format!("{base}/kill-switch"),
        Some(json!({ "engage": true, "reason": "test" })),
        StatusCode::ACCEPTED,
    )
    .await;
    s.clock(&run, json!({ "action": "step", "step": "minute" })).await;
    s.wait_for(&format!("{base}/portfolio"), 60, |p| {
        p["kill"]["type"] == json!("engaged")
    })
    .await;
    s.check(
        POST,
        &r("/orders"),
        &format!("{base}/orders"),
        Some(order),
        StatusCode::FORBIDDEN,
    )
    .await;
    let cancelled = s
        .get_ok(&r("/orders/{order_id}"), &format!("{base}/orders/{manual}"))
        .await;
    assert_eq!(cancelled["data"]["order"]["status"], json!("cancelled"));
    s.check(
        POST,
        &r("/clock"),
        &clock_path,
        Some(json!({ "action": "play", "speed": 7 })),
        StatusCode::UNPROCESSABLE_ENTITY,
    )
    .await;

    // Stop: the run becomes a stored run once a new paper run replaces it.
    s.clock(&run, json!({ "action": "stop" })).await;
    s.wait_for(&format!("/api/v1/runs/{run}"), 60, |i| {
        i["status"] == json!("interrupted")
    })
    .await;
    s.check(
        POST,
        &r("/clock"),
        &clock_path,
        Some(json!({ "action": "play" })),
        StatusCode::CONFLICT,
    )
    .await;
    let next = s.create_paper(trading_run(9, 6, 1)).await;
    s.get_ok(&r("/clock"), &clock_path).await;
    market(&s, &run, &ticker, false).await;
    screener(&s, &run, &ticker).await;
    records(&s, &run).await;
    s.get_ok(&r("/truth/report"), &format!("{base}/truth/report"))
        .await;
    s.clock(&next, json!({ "action": "stop" })).await;
    s.check(
        DELETE,
        &r(""),
        &format!("/api/v1/runs/{run}"),
        None,
        StatusCode::OK,
    )
    .await;
    s.check(
        GET,
        &r(""),
        &format!("/api/v1/runs/{run}"),
        None,
        StatusCode::NOT_FOUND,
    )
    .await;

    // A headless run and a backtest on the worker pool.
    let body = json!({ "mode": "backtest", "seed": 3, "sessions": 1, "burn_in_sessions": 2, "market": { "universe_size": 6 } });
    let v = s
        .check(
            POST,
            "/api/v1/runs",
            "/api/v1/runs",
            Some(body),
            StatusCode::CREATED,
        )
        .await;
    let bt_run = v["data"]["config"]["id"].as_str().unwrap().to_owned();
    let done = s
        .wait_for(&format!("/api/v1/runs/{bt_run}"), 600, |i| {
            i["status"] == json!("completed")
        })
        .await;
    assert_eq!(done["config"]["burn_in_sessions"], json!(2));
    assert_eq!(done["burn_in"]["sessions"], json!(2), "{done}");
    assert_eq!(done["sessions_done"], json!(1));
    let body = json!({ "seeds": { "from": 1, "count": 2 }, "sessions": 1, "label": "api-test", "market": { "universe_size": 6 } });
    let v = s
        .check(
            POST,
            "/api/v1/backtests",
            "/api/v1/backtests",
            Some(body),
            StatusCode::ACCEPTED,
        )
        .await;
    let rid = v["data"]["report_id"].as_str().unwrap().to_owned();
    s.get_ok("/api/v1/backtests", "/api/v1/backtests").await;
    let bt = "/api/v1/backtests/{report_id}";
    s.wait_for(&format!("/api/v1/backtests/{rid}"), 900, |d| {
        d["status"] == json!("completed")
    })
    .await;
    let rep = s.get_ok(bt, &format!("/api/v1/backtests/{rid}")).await;
    assert_eq!(rep["data"]["seeds"].as_array().unwrap().len(), 2);
    assert!(s.dir.path().join("runs").join(&rid).join("report.json").exists());
    s.check(
        DELETE,
        bt,
        &format!("/api/v1/backtests/{rid}"),
        None,
        StatusCode::OK,
    )
    .await;
    s.check(
        GET,
        bt,
        &format!("/api/v1/backtests/{rid}"),
        None,
        StatusCode::NOT_FOUND,
    )
    .await;

    // Settable keys, paging with offset and total, a sweep with keep_events and set, a comparison.
    let keys = s.get_ok("/api/v1/config/keys", "/api/v1/config/keys").await;
    // Every list carries meta.total; the keys come in one answer, so it equals their count.
    assert_eq!(
        keys["meta"]["total"].as_u64(),
        Some(keys["data"].as_array().unwrap().len() as u64)
    );
    let keys = keys["data"].as_array().unwrap();
    assert!(keys.iter().any(|k| k["key"] == json!("policy.risk_per_trade")));
    assert!(
        keys.iter()
            .any(|k| k["key"] == json!("strategies.orb_long.enabled") && k["value"] == json!(true))
    );
    let body = json!({
        "seeds": { "from": 1, "count": 2 }, "sessions": 1, "label": "sweep-test", "burn_in_sessions": 0,
        "preset": "exercise", "market": { "universe_size": 6 }, "keep_events": true,
        "set": { "strategies.orb_long.target_r": 2.5 }, "enable_only": ["orb_long", "vwap_pullback_long"],
        "sweep": { "policy.risk_per_trade": [0.002, 0.003] }
    });
    let v = s
        .check(
            POST,
            "/api/v1/backtests",
            "/api/v1/backtests",
            Some(body),
            StatusCode::ACCEPTED,
        )
        .await;
    let ids: Vec<String> = v["data"]["report_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids.len(), 2);
    let sweep = v["data"]["sweep_id"].as_str().unwrap().to_owned();
    for id in &ids {
        s.wait_for(&format!("/api/v1/backtests/{id}"), 900, |d| {
            d["status"] == json!("completed")
        })
        .await;
    }
    let sw = s
        .get_ok(
            "/api/v1/backtests/sweeps/{sweep_id}",
            &format!("/api/v1/backtests/sweeps/{sweep}"),
        )
        .await;
    assert_eq!(sw["data"]["points"].as_array().unwrap().len(), 2);
    assert_eq!(sw["data"]["points"][0]["trials"], json!(2));
    assert_eq!(sw["data"]["keys"], json!(["policy.risk_per_trade"]));
    let page = s
        .get_ok("/api/v1/backtests", "/api/v1/backtests?limit=1&offset=1")
        .await;
    assert_eq!(page["data"].as_array().unwrap().len(), 1);
    assert_eq!(page["meta"]["total"], json!(2), "{}", page["meta"]);
    let cmp = s
        .get_ok(
            "/api/v1/backtests/compare",
            &format!("/api/v1/backtests/compare?a={}&b={}", ids[0], ids[1]),
        )
        .await;
    assert_eq!(cmp["data"]["paired"], json!(true));
    assert_eq!(cmp["data"]["metrics"][0]["metric"], json!("net_return"));
    // keep_events stored the plans of a backtest run.
    let rep = s.get_ok(bt, &format!("/api/v1/backtests/{}", ids[0])).await;
    let run0 = rep["data"]["seeds"][0]["run_id"].as_str().unwrap().to_owned();
    let (st, plans) = s
        .call(GET, &format!("/api/v1/runs/{run0}/plans?limit=1"), None)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert!(plans["meta"]["total"].as_u64().is_some(), "{}", plans["meta"]);

    // The case library: list, one case, a stored run with its expectation table, a paused start.
    let cdir = s.dir.path().join("cases").join("demo");
    std::fs::create_dir_all(&cdir).unwrap();
    std::fs::write(
        cdir.join("flat.toml"),
        r#"id = "demo.flat"
title = "A run completes"
shows = "docs/11-testing-and-evaluation.md#10-the-case-library"
level = "run"
covers = ["topic:demo:flat"]

[run]
seed = 3
sessions = 1
preset = "exercise"
market = { universe_size = 6 }

[[expect]]
kind = "run"
status = "completed"
note = "the run completes"
"#,
    )
    .unwrap();
    let list = s.get_ok("/api/v1/cases", "/api/v1/cases?group=demo").await;
    assert_eq!(list["data"][0]["id"], json!("demo.flat"));
    assert_eq!(list["meta"]["total"], json!(1));
    let one = s
        .get_ok("/api/v1/cases/{case_id}", "/api/v1/cases/demo.flat")
        .await;
    assert!(one["data"]["file"].as_str().unwrap().contains("demo.flat"));
    let run = s
        .check(
            POST,
            "/api/v1/cases/{case_id}/run",
            "/api/v1/cases/demo.flat/run",
            None,
            StatusCode::CREATED,
        )
        .await;
    let r = &run["data"]["result"];
    assert_eq!(r["expectations"][0]["passed"], json!(true), "{r}");
    assert_eq!(r["hash_ok"], json!(false), "no stored hash in the test library");
    let case_run = run["data"]["run_id"].as_str().unwrap().to_owned();
    let (st, info) = s.call(GET, &format!("/api/v1/runs/{case_run}"), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        info["data"]["config"]["label"],
        json!("exercise: case: demo.flat")
    );
    let one = s
        .get_ok("/api/v1/cases/{case_id}", "/api/v1/cases/demo.flat")
        .await;
    assert_eq!(one["data"]["last"]["id"], json!("demo.flat"));
    let paused = s
        .check(
            POST,
            "/api/v1/cases/{case_id}/run",
            "/api/v1/cases/demo.flat/run",
            Some(json!({ "paused": true })),
            StatusCode::CREATED,
        )
        .await;
    assert_eq!(paused["data"]["paused"], json!(true));
    let (st, _) = s.call(GET, "/api/v1/cases/demo.nothing", None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let missing = s.uncovered();
    assert!(
        missing.is_empty(),
        "operations never answered with success: {missing:?}"
    );
}
