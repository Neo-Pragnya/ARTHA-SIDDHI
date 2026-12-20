//! The console's API needs decided for WP-33 (docs/plan/wp-32-33-follow-ups.md, items 1–14), one test
//! per item, plus the ticker on plan, order, fill, trade and position items. Each test runs its own
//! small paper run; every body is validated against the OpenAPI document. Results are on a synthetic
//! market.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::too_many_lines)]

mod common;

use axum::http::{Method, StatusCode};
use common::{TestServer, start, trading_run};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const GET: Method = Method::GET;
const POST: Method = Method::POST;

fn r(t: &str) -> String {
    format!("/api/v1/runs/{{run_id}}{t}")
}

/// A forced trend-up paper run without burn-in (`universe` symbols, `sessions` sessions).
fn quick_run(seed: u64, universe: u32, sessions: u32) -> Value {
    let mut b = trading_run(seed, universe, sessions);
    b["burn_in_sessions"] = json!(0);
    b
}

/// Starts `body`, makes one manual round trip in symbol 1 during the first session (so the run has
/// orders, fills and a trade whatever the playbooks do), then plays it to the end.
async fn played(body: Value) -> (TestServer, String) {
    let sessions = body["sessions"].as_u64().unwrap();
    let (s, run) = mid_session(body, 2).await;
    let base = format!("/api/v1/runs/{run}");
    let ticker = tickers(&s, &run).await[&1].clone();
    let bars = s
        .get_ok(
            &r("/symbols/{ticker}/bars"),
            &format!("{base}/symbols/{ticker}/bars?tf=1m"),
        )
        .await;
    let close = items(&bars).last().unwrap()["c"].as_f64().unwrap();
    let stop = (close * 0.9 * 100.0).round() / 100.0;
    let buy =
        json!({ "ticker": ticker, "side": "buy", "qty": 10, "kind": { "type": "market" }, "stop_px": stop });
    s.check(
        POST,
        &r("/orders"),
        &format!("{base}/orders"),
        Some(buy),
        StatusCode::ACCEPTED,
    )
    .await;
    for _ in 0..2 {
        s.clock(&run, json!({ "action": "step", "step": "minute" })).await;
    }
    s.wait_for(&format!("{base}/positions"), 120, |p| {
        !p.as_array().unwrap().is_empty()
    })
    .await;
    s.check(
        POST,
        &r("/positions/{ticker}/close"),
        &format!("{base}/positions/{ticker}/close"),
        None,
        StatusCode::ACCEPTED,
    )
    .await;
    s.clock(&run, json!({ "action": "play", "speed": 0 })).await;
    s.wait_for(&format!("/api/v1/runs/{run}"), 900, |i| {
        i["status"] == json!("completed") && i["sessions_done"] == json!(sessions)
    })
    .await;
    (s, run)
}

/// Steps a new run into its first session, `scans` focused scans (five minutes apart) after the open.
async fn mid_session(body: Value, scans: u64) -> (TestServer, String) {
    let s = start().await;
    let run = s.create_paper(body).await;
    for _ in 0..scans {
        s.clock(&run, json!({ "action": "step", "step": "scan" })).await;
    }
    s.wait_for(&format!("/api/v1/runs/{run}/clock"), 600, |c| {
        c["session"] == json!("regular") && c["minute_of_session"].as_u64().unwrap_or(0) >= 5 * scans
    })
    .await;
    (s, run)
}

fn items(v: &Value) -> &Vec<Value> {
    v["data"].as_array().unwrap()
}

/// Ticker of each symbol id of a run.
async fn tickers(s: &TestServer, run: &str) -> BTreeMap<u64, String> {
    let v = s
        .get_ok(&r("/symbols"), &format!("/api/v1/runs/{run}/symbols"))
        .await;
    items(&v)
        .iter()
        .map(|x| {
            (
                x["id"].as_u64().unwrap(),
                x["ticker"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_01_screener_top_pattern_is_a_full_probability() {
    let (s, run) = mid_session(quick_run(7, 12, 1), 2).await;
    let v = s
        .get_ok(&r("/screener"), &format!("/api/v1/runs/{run}/screener"))
        .await;
    let rows = items_of(&v["data"]["candidates"]);
    assert!(
        rows.iter().all(|x| x.get("top_pattern_p").is_none()),
        "the bare number is gone"
    );
    let tp: Vec<&Value> = rows
        .iter()
        .filter_map(|x| x.get("top_pattern"))
        .filter(|t| !t.is_null())
        .collect();
    assert!(!tp.is_empty(), "some row has a top pattern");
    for t in tp {
        assert!(t["kind"].is_string());
        for k in ["p", "raw", "lo", "hi", "n"] {
            assert!(t["prob"][k].is_number(), "prob.{k}: {t}");
        }
        assert!(t["prob"]["status"].is_string());
    }
}

fn items_of(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_02_fills_and_trades_filter_by_symbol() {
    let (s, run) = played(quick_run(7, 12, 2)).await;
    let base = format!("/api/v1/runs/{run}");
    let fills = s.get_ok(&r("/fills"), &format!("{base}/fills?limit=500")).await;
    let trades = s.get_ok(&r("/trades"), &format!("{base}/trades?limit=500")).await;
    let t0 = items(&trades)
        .first()
        .expect("the manual round trip closed a trade")["ticker"]
        .as_str()
        .unwrap()
        .to_owned();
    let f1 = s
        .get_ok(&r("/fills"), &format!("{base}/fills?symbol={t0}&limit=500"))
        .await;
    let tr1 = s
        .get_ok(&r("/trades"), &format!("{base}/trades?symbol={t0}&limit=500"))
        .await;
    let count = |v: &Value| items(v).iter().filter(|x| x["ticker"] == json!(t0)).count();
    assert!(!items(&f1).is_empty() && !items(&tr1).is_empty());
    assert_eq!(items(&f1).len(), count(&fills));
    assert_eq!(items(&tr1).len(), count(&trades));
    assert!(
        items(&f1)
            .iter()
            .chain(items(&tr1))
            .all(|x| x["ticker"] == json!(t0))
    );
    s.check(
        GET,
        &r("/fills"),
        &format!("{base}/fills?symbol=NOPE"),
        None,
        StatusCode::NOT_FOUND,
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_03_regime_is_documented_as_a_filtered_posterior() {
    let s = start().await;
    let op = &s.doc["paths"]["/api/v1/runs/{run_id}/regime"]["get"];
    let text = op.to_string();
    assert!(
        text.contains("filtered model posterior") && text.contains("no calibration status"),
        "{op}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_04_rv_pace_series_matches_the_feature() {
    let (s, run) = mid_session(quick_run(7, 12, 1), 3).await;
    let base = format!("/api/v1/runs/{run}");
    let syms = tickers(&s, &run).await;
    let ticker = syms.get(&1).unwrap();
    let ind = s
        .get_ok(
            &r("/symbols/{ticker}/indicators"),
            &format!("{base}/symbols/{ticker}/indicators?tf=1m&set=rv_pace,rsi"),
        )
        .await;
    let series = &ind["data"]["series"];
    assert!(series.get("rsi").is_some() && series.get("vwap").is_none());
    let rv = series["rv_pace"].as_array().unwrap();
    assert_eq!(rv.len(), ind["data"]["ts"].as_array().unwrap().len());
    let last = rv.last().unwrap().as_f64().expect("a value at the last minute");
    let f = s
        .get_ok(
            &r("/symbols/{ticker}/features"),
            &format!("{base}/symbols/{ticker}/features"),
        )
        .await;
    let want = f["data"]["intraday"]["rv_pace"].as_f64().unwrap();
    assert!(
        (last - want).abs() <= 1e-9 * want.abs().max(1.0),
        "{last} vs feature {want}"
    );
    // 5-minute bars carry the value after their last minute; daily bars have none.
    let d1 = s
        .get_ok(
            &r("/symbols/{ticker}/indicators"),
            &format!("{base}/symbols/{ticker}/indicators?tf=1d&set=rv_pace"),
        )
        .await;
    assert!(
        d1["data"]["series"]["rv_pace"]
            .as_array()
            .unwrap()
            .iter()
            .all(Value::is_null)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_05_manual_order_client_ref_reaches_decision_and_orders() {
    let (s, run) = mid_session(quick_run(7, 12, 1), 2).await;
    let base = format!("/api/v1/runs/{run}");
    let syms = tickers(&s, &run).await;
    let ticker = syms.get(&2).unwrap();
    let bars = s
        .get_ok(
            &r("/symbols/{ticker}/bars"),
            &format!("{base}/symbols/{ticker}/bars?tf=1m"),
        )
        .await;
    let close = items(&bars).last().unwrap()["c"].as_f64().unwrap();
    let stop = (close * 0.95 * 100.0).round() / 100.0;
    let body =
        json!({ "ticker": ticker, "side": "buy", "qty": 10, "kind": { "type": "market" }, "stop_px": stop });
    let a1 = s
        .check(
            POST,
            &r("/orders"),
            &format!("{base}/orders"),
            Some(body.clone()),
            StatusCode::ACCEPTED,
        )
        .await;
    let a2 = s
        .check(
            POST,
            &r("/orders"),
            &format!("{base}/orders"),
            Some(body),
            StatusCode::ACCEPTED,
        )
        .await;
    let c1 = a1["data"]["client_ref"].as_str().unwrap().to_owned();
    assert_eq!(c1, "mo-1");
    assert_eq!(a2["data"]["client_ref"], json!("mo-2"));
    s.clock(&run, json!({ "action": "step", "step": "minute" })).await;
    let dec = s
        .wait_for(&format!("{base}/decisions?limit=500"), 120, |d| {
            d.as_array().unwrap().iter().any(|x| x["client_ref"] == json!(c1))
        })
        .await;
    let d = dec
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["client_ref"] == json!(c1))
        .unwrap();
    assert_eq!(d["subject"]["type"], json!("manual"), "{d}");
    let orders = s.get_ok(&r("/orders"), &format!("{base}/orders?limit=500")).await;
    let mine: Vec<&Value> = items(&orders)
        .iter()
        .filter(|o| o["intent"]["client_ref"] == json!(c1))
        .collect();
    if d["approved"] == json!(true) {
        assert_eq!(mine.len(), 2, "entry and its stop carry the reference");
        assert!(mine.iter().all(|o| o["intent"]["decision"] == d["id"]));
    } else {
        assert_eq!(mine.len(), 0);
    }
    // Plan orders carry no reference.
    assert!(
        items(&orders)
            .iter()
            .filter(|o| !o["intent"]["plan"].is_null())
            .all(|o| o["intent"]["client_ref"].is_null())
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_06_plan_items_carry_the_latest_allocation() {
    let (s, run) = played(quick_run(7, 12, 2)).await;
    let base = format!("/api/v1/runs/{run}");
    let plans = s.get_ok(&r("/plans"), &format!("{base}/plans?limit=500")).await;
    let mut sized = 0;
    for p in items(&plans).iter().take(40) {
        let id = p["id"].as_u64().unwrap();
        let t = s
            .get_ok(&r("/plans/{plan_id}"), &format!("{base}/plans/{id}"))
            .await;
        let alloc = &t["data"]["allocation"];
        if alloc.is_null() {
            assert!(p["qty"].is_null() && p["binding"].is_null());
        } else {
            sized += 1;
            assert_eq!(p["qty"], alloc["qty"]);
            assert_eq!(p["binding"], alloc["binding"]);
        }
        assert_eq!(t["data"]["plan"]["qty"], p["qty"]);
    }
    assert!(sized > 0, "some plan was sized");
    let shadow = s
        .get_ok(&r("/plans"), &format!("{base}/plans?shadow=only&limit=50"))
        .await;
    assert!(
        items(&shadow).iter().all(|p| p["qty"].is_null()),
        "shadow plans are never sized"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_07_plans_and_abstentions_filter_by_day() {
    let (s, run) = played(quick_run(7, 12, 2)).await;
    let base = format!("/api/v1/runs/{run}");
    let all = s
        .get_ok(&r("/plans"), &format!("{base}/plans?shadow=include&limit=500"))
        .await;
    let ab_all = s
        .get_ok(&r("/abstentions"), &format!("{base}/abstentions?limit=500"))
        .await;
    let day_of = |ts: &Value| {
        let t = artha_core::time::Ts::parse_rfc3339(ts.as_str().unwrap()).unwrap();
        artha_core::calendar::Calendar::trading_day_of(&artha_core::calendar::UsEquityCalendar, t)
            .0
            .to_string()
    };
    let mut days: Vec<String> = items(&all).iter().map(|p| day_of(&p["created"])).collect();
    days.sort();
    days.dedup();
    assert_ne!(days.len(), 0);
    for d in &days {
        let v = s
            .get_ok(
                &r("/plans"),
                &format!("{base}/plans?shadow=include&day={d}&limit=500"),
            )
            .await;
        let want = items(&all).iter().filter(|p| &day_of(&p["created"]) == d).count();
        assert_eq!(items(&v).len(), want, "plans on {d}");
        let a = s
            .get_ok(
                &r("/abstentions"),
                &format!("{base}/abstentions?day={d}&limit=500"),
            )
            .await;
        let want = items(&ab_all)
            .iter()
            .filter(|x| &day_of(&x["as_of"]) == d)
            .count();
        assert_eq!(items(&a).len(), want, "abstentions on {d}");
    }
    let none = s
        .get_ok(&r("/plans"), &format!("{base}/plans?day=2024-07-04"))
        .await;
    assert_eq!(items(&none).len(), 0);
    s.check(
        GET,
        &r("/plans"),
        &format!("{base}/plans?day=yesterday"),
        None,
        StatusCode::BAD_REQUEST,
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_08_portfolio_lists_pending_settlements() {
    let (s, run) = played(quick_run(7, 12, 2)).await;
    let base = format!("/api/v1/runs/{run}");
    let p = s.get_ok(&r("/portfolio"), &format!("{base}/portfolio")).await;
    let ps = p["data"]["pending_settlements"].as_array().unwrap();
    let sum: f64 = ps.iter().map(|x| x["amount"].as_f64().unwrap()).sum();
    let unsettled = p["data"]["cash"]["unsettled"].as_f64().unwrap();
    assert!((sum - unsettled).abs() < 1e-6, "{sum} vs {unsettled}");
    let days: Vec<&str> = ps.iter().map(|x| x["settle_day"].as_str().unwrap()).collect();
    let mut sorted = days.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(days, sorted, "ascending, one entry per day");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_09_loss_checks_state_positive_losses() {
    let (s, run) = played(quick_run(7, 12, 2)).await;
    let base = format!("/api/v1/runs/{run}");
    let d = s
        .get_ok(&r("/decisions"), &format!("{base}/decisions?limit=500"))
        .await;
    let policy = s.get_ok(&r("/policy"), &format!("{base}/policy")).await;
    let mut seen = 0;
    for dec in items(&d) {
        for c in dec["checks"].as_array().unwrap() {
            let (code, value, limit) = (
                c["code"].as_str().unwrap(),
                c["value"].as_f64().unwrap(),
                c["limit"].as_f64().unwrap(),
            );
            if code == "daily_loss_limit" {
                seen += 1;
                assert_eq!(limit, policy["data"]["max_daily_loss"].as_f64().unwrap());
            } else if code == "drawdown_limit" {
                assert_eq!(limit, policy["data"]["max_drawdown"].as_f64().unwrap());
                assert!(value >= 0.0);
            } else {
                continue;
            }
            assert!(limit > 0.0);
            if c["passed"] == json!(true) {
                assert!(value <= limit, "{c}");
            }
        }
    }
    assert!(seen > 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_10_backtest_list_has_seed_progress() {
    let s = start().await;
    let body =
        json!({ "seeds": [1, 2], "sessions": 1, "burn_in_sessions": 0, "market": { "universe_size": 6 } });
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
    let first = s.get_ok("/api/v1/backtests", "/api/v1/backtests").await;
    let item = items(&first)
        .iter()
        .find(|x| x["report_id"] == json!(rid))
        .unwrap()
        .clone();
    assert_eq!(item["seeds_total"], json!(2));
    assert!(item["seeds_done"].as_u64().unwrap() <= 2);
    s.wait_for(&format!("/api/v1/backtests/{rid}"), 900, |d| {
        d["status"] == json!("completed")
    })
    .await;
    let done = s.get_ok("/api/v1/backtests", "/api/v1/backtests").await;
    let item = items(&done)
        .iter()
        .find(|x| x["report_id"] == json!(rid))
        .unwrap();
    assert_eq!(
        (item["seeds_total"].clone(), item["seeds_done"].clone()),
        (json!(2), json!(2))
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_11_run_list_items_carry_the_headline_result() {
    let s = start().await;
    let run = s.create_paper(quick_run(7, 12, 2)).await;
    let before = s.get_ok("/api/v1/runs", "/api/v1/runs").await;
    let it = items(&before)
        .iter()
        .find(|x| x["config"]["id"] == json!(run))
        .unwrap();
    assert!(
        it["net_pnl"].is_null() && it["trades"].is_null(),
        "no session closed yet"
    );
    s.clock(&run, json!({ "action": "play", "speed": 0 })).await;
    s.wait_for(&format!("/api/v1/runs/{run}"), 900, |i| {
        i["status"] == json!("completed")
    })
    .await;
    let after = s.get_ok("/api/v1/runs", "/api/v1/runs").await;
    let it = items(&after)
        .iter()
        .find(|x| x["config"]["id"] == json!(run))
        .unwrap();
    let ev = s
        .get_ok(&r("/evaluation"), &format!("/api/v1/runs/{run}/evaluation"))
        .await;
    let net = ev["data"]["equity"].as_f64().unwrap() - ev["data"]["start_equity"].as_f64().unwrap();
    assert!((it["net_pnl"].as_f64().unwrap() - net).abs() < 1e-6, "{it}");
    assert_eq!(it["trades"], ev["data"]["overall"]["trades"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_12_backtest_report_has_an_equity_band() {
    let s = start().await;
    let body = json!({ "seeds": { "from": 1, "count": 3 }, "sessions": 2, "burn_in_sessions": 0, "market": { "universe_size": 6 } });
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
    s.wait_for(&format!("/api/v1/backtests/{rid}"), 900, |d| {
        d["status"] == json!("completed")
    })
    .await;
    let rep = s
        .get_ok(
            "/api/v1/backtests/{report_id}",
            &format!("/api/v1/backtests/{rid}"),
        )
        .await;
    let band = rep["data"]["equity_band"].as_array().unwrap();
    assert_eq!(band.len(), 2, "one point per session");
    for (i, p) in band.iter().enumerate() {
        assert_eq!(p["day_index"], json!(i));
        let (lo, mid, hi) = (
            p["p05"].as_f64().unwrap(),
            p["p50"].as_f64().unwrap(),
            p["p95"].as_f64().unwrap(),
        );
        assert!(lo <= mid && mid <= hi && lo > 0.5 && hi < 1.5, "{p}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_13_indicator_keys_are_listed_and_rsi_is_served() {
    let (s, run) = mid_session(quick_run(7, 12, 1), 2).await;
    let op = &s.doc["paths"]["/api/v1/runs/{run_id}/symbols/{ticker}/indicators"]["get"];
    let set = op["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == json!("set"))
        .unwrap()
        .to_string();
    for key in [
        "vwap", "ema9", "ema20", "bb_mid", "bb_upper", "bb_lower", "atr", "`rsi`", "volume", "rv_pace",
    ] {
        assert!(set.contains(key), "set= description lists {key}: {set}");
    }
    let syms = tickers(&s, &run).await;
    let ticker = syms.get(&1).unwrap();
    let v = s
        .get_ok(
            &r("/symbols/{ticker}/indicators"),
            &format!("/api/v1/runs/{run}/symbols/{ticker}/indicators?tf=1m"),
        )
        .await;
    let keys: Vec<&String> = v["data"]["series"].as_object().unwrap().keys().collect();
    for key in [
        "vwap", "ema9", "ema20", "bb_mid", "bb_upper", "bb_lower", "atr", "rsi", "volume", "rv_pace",
    ] {
        assert!(keys.iter().any(|k| *k == key), "default set has {key}: {keys:?}");
    }
    s.check(
        GET,
        &r("/symbols/{ticker}/indicators"),
        &format!("/api/v1/runs/{run}/symbols/{ticker}/indicators?set=macd"),
        None,
        StatusCode::BAD_REQUEST,
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_14_portfolio_history_honours_every() {
    let (s, run) = played(quick_run(7, 12, 2)).await;
    let base = format!("/api/v1/runs/{run}");
    let h = |e: &'static str| {
        let s = &s;
        let base = base.clone();
        async move {
            let v = s
                .get_ok(
                    &r("/portfolio/history"),
                    &format!("{base}/portfolio/history?every={e}"),
                )
                .await;
            items(&v).clone()
        }
    };
    let five = h("5m").await;
    let session = h("session").await;
    let day = h("day").await;
    assert_eq!(day.len(), 2, "one point per session close");
    assert_eq!(day, session);
    assert!(five.len() > 2 * 70, "five-minute points: {}", five.len());
    s.check(
        GET,
        &r("/portfolio/history"),
        &format!("{base}/portfolio/history?every=1m"),
        None,
        StatusCode::BAD_REQUEST,
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn items_carry_the_ticker_next_to_the_symbol_id() {
    let (s, run) = played(quick_run(7, 12, 2)).await;
    let base = format!("/api/v1/runs/{run}");
    let syms = tickers(&s, &run).await;
    let check = |v: &Value, sym: &dyn Fn(&Value) -> u64| {
        for x in items(v) {
            assert_eq!(x["ticker"].as_str().unwrap(), syms[&sym(x)], "{x}");
        }
    };
    let plans = s.get_ok(&r("/plans"), &format!("{base}/plans?limit=500")).await;
    check(&plans, &|x| x["symbol"].as_u64().unwrap());
    let orders = s.get_ok(&r("/orders"), &format!("{base}/orders?limit=500")).await;
    check(&orders, &|x| x["intent"]["symbol"].as_u64().unwrap());
    let fills = s.get_ok(&r("/fills"), &format!("{base}/fills?limit=500")).await;
    check(&fills, &|x| x["symbol"].as_u64().unwrap());
    let trades = s.get_ok(&r("/trades"), &format!("{base}/trades?limit=500")).await;
    check(&trades, &|x| x["symbol"].as_u64().unwrap());
    let pos = s.get_ok(&r("/positions"), &format!("{base}/positions")).await;
    check(&pos, &|x| x["symbol"].as_u64().unwrap());
    assert!(!items(&orders).is_empty() && !items(&trades).is_empty());
    let id = items(&orders)[0]["id"].as_u64().unwrap();
    let o = s
        .get_ok(&r("/orders/{order_id}"), &format!("{base}/orders/{id}"))
        .await;
    assert!(o["data"]["order"]["ticker"].is_string());
    let o_fills = o["data"]["fills"].as_array().unwrap();
    assert!(
        o_fills
            .iter()
            .all(|f| f["ticker"] == o["data"]["order"]["ticker"])
    );
    if let Some(pid) = items(&plans).first().map(|p| p["id"].as_u64().unwrap()) {
        let t = s
            .get_ok(&r("/plans/{plan_id}"), &format!("{base}/plans/{pid}"))
            .await;
        let tk = t["data"]["plan"]["ticker"].clone();
        assert!(tk.is_string());
        assert!(
            t["data"]["orders"]
                .as_array()
                .unwrap()
                .iter()
                .all(|o| o["ticker"] == tk)
        );
        assert!(
            t["data"]["fills"]
                .as_array()
                .unwrap()
                .iter()
                .all(|f| f["ticker"] == tk)
        );
        assert!(t["data"]["trade"].is_null() || t["data"]["trade"]["ticker"] == tk);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn wp32_defaults_and_meta_show_burn_in_and_preset() {
    let s = start().await;
    let d = s
        .get_ok("/api/v1/config/defaults", "/api/v1/config/defaults")
        .await;
    assert_eq!(d["data"]["burn_in_sessions"], json!(20));
    assert!(d["data"]["preset"].is_null());
    let m = s.get_ok("/api/v1/meta", "/api/v1/meta").await;
    assert_eq!(m["data"]["exercise"], json!(false));
}
