//! The axum application: routes, the WebSocket, the console fallback, the optional access token,
//! and the bind rule of docs/02 §13.

use crate::routes::{backtests, cases, evaluation, market, plans, portfolio, runs, screener, system};
use crate::state::AppState;
use crate::{console, ws};
use artha_core::config::app::ServerConfig;
use axum::Router;
use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use std::net::SocketAddr;
use tower_http::compression::CompressionLayer;
use tower_http::trace::TraceLayer;

/// The REST routes under `/api/v1`.
fn api() -> Router<AppState> {
    let run = "/runs/{run_id}";
    let sym = "/runs/{run_id}/symbols/{ticker}";
    Router::new()
        .route("/health", get(system::health))
        .route("/meta", get(system::meta))
        .route("/metrics", get(system::metrics))
        .route("/config/defaults", get(system::config_defaults))
        .route("/config/keys", get(system::config_keys))
        .route("/openapi.json", get(system::openapi_json))
        .route("/runs", get(runs::list_runs).post(runs::create_run))
        .route(run, get(runs::get_run).delete(runs::delete_run))
        .route(
            &format!("{run}/clock"),
            get(runs::get_clock).post(runs::post_clock),
        )
        .route(&format!("{run}/symbols"), get(market::symbols))
        .route(sym, get(market::symbol))
        .route(&format!("{sym}/bars"), get(market::bars))
        .route(&format!("{sym}/indicators"), get(market::indicators))
        .route(&format!("{sym}/features"), get(market::features))
        .route(&format!("{sym}/catalysts"), get(market::catalysts))
        .route(&format!("{sym}/inference"), get(screener::inference))
        .route(
            &format!("{sym}/inference/history"),
            get(screener::inference_history),
        )
        .route(&format!("{run}/halts"), get(market::halts))
        .route(&format!("{run}/screener"), get(screener::screener))
        .route(
            &format!("{run}/screener/history"),
            get(screener::screener_history),
        )
        .route(&format!("{run}/regime"), get(screener::regime))
        .route(&format!("{run}/regime/history"), get(screener::regime_history))
        .route(&format!("{run}/plans"), get(plans::plans))
        .route(&format!("{run}/plans/{{plan_id}}"), get(plans::plan))
        .route(&format!("{run}/abstentions"), get(plans::abstentions))
        .route(&format!("{run}/decisions"), get(plans::decisions))
        .route(&format!("{run}/policy"), get(plans::policy))
        .route(&format!("{run}/kill-switch"), post(plans::kill_switch))
        .route(&format!("{run}/strategies"), get(plans::strategies))
        .route(
            &format!("{run}/strategies/{{strategy_id}}"),
            post(plans::set_strategy),
        )
        .route(&format!("{run}/portfolio"), get(portfolio::portfolio))
        .route(
            &format!("{run}/portfolio/history"),
            get(portfolio::portfolio_history),
        )
        .route(&format!("{run}/positions"), get(portfolio::positions))
        .route(
            &format!("{run}/positions/{{ticker}}/close"),
            post(portfolio::close_position),
        )
        .route(&format!("{run}/ledger"), get(portfolio::ledger))
        .route(
            &format!("{run}/orders"),
            get(portfolio::orders).post(portfolio::place_order),
        )
        .route(&format!("{run}/orders/{{order_id}}"), get(portfolio::order))
        .route(
            &format!("{run}/orders/{{order_id}}/cancel"),
            post(portfolio::cancel_order),
        )
        .route(&format!("{run}/fills"), get(portfolio::fills))
        .route(&format!("{run}/trades"), get(evaluation::trades))
        .route(&format!("{run}/evaluation"), get(evaluation::evaluation))
        .route(&format!("{run}/evaluation/groups"), get(evaluation::groups))
        .route(
            &format!("{run}/evaluation/calibration"),
            get(evaluation::calibration),
        )
        .route(&format!("{run}/truth/report"), get(evaluation::truth_report))
        .route(
            &format!("{run}/truth/symbols/{{ticker}}"),
            get(evaluation::truth_symbol),
        )
        .route(
            "/backtests",
            get(backtests::list_backtests).post(backtests::create_backtest),
        )
        .route("/backtests/compare", get(backtests::compare))
        .route("/backtests/sweeps/{sweep_id}", get(backtests::get_sweep))
        .route(
            "/backtests/{report_id}",
            get(backtests::get_backtest).delete(backtests::delete_backtest),
        )
        .route("/cases", get(cases::list_cases))
        .route("/cases/{case_id}", get(cases::get_case))
        .route("/cases/{case_id}/run", post(cases::run_case))
}

/// The whole application with its state.
pub fn router(state: AppState) -> Router {
    let token = state.options().access_token.clone();
    let mut app = Router::new()
        .nest("/api/v1", api())
        .route("/ws", get(ws::handler))
        .fallback(console::serve)
        .with_state(state.clone());
    if token.is_some() {
        app = app.layer(axum::middleware::from_fn_with_state(state, require_token));
    }
    app.layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
}

/// With remote binding allowed, every request carries `Authorization: Bearer <token>` (or `?token=` on `/ws`).
async fn require_token(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let Some(expected) = state.options().access_token.as_deref() else {
        return next.run(req).await;
    };
    let header_ok = req
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.strip_prefix("Bearer ").is_some_and(|t| t == expected));
    let query_ok = req.uri().query().is_some_and(|q| {
        q.split('&')
            .any(|kv| kv.strip_prefix("token=").is_some_and(|t| t == expected))
    });
    if header_ok || query_ok {
        next.run(req).await
    } else {
        crate::error::ApiError::refused("missing or wrong access token").into_response()
    }
}

/// The bind rule of docs/02 §13: a non-loopback address needs `allow_remote = true` and an access token.
pub fn check_bind(addr: SocketAddr, server: &ServerConfig) -> Result<(), String> {
    if addr.ip().is_loopback() {
        return Ok(());
    }
    if !server.allow_remote {
        return Err(format!(
            "refusing to bind to {addr}: not a loopback address (set server.allow_remote = true and server.access_token to allow it)"
        ));
    }
    if server.access_token.trim().is_empty() {
        return Err(format!(
            "refusing to bind to {addr}: server.allow_remote needs a non-empty server.access_token"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_rule() {
        let mut s = ServerConfig::default();
        assert!(check_bind("127.0.0.1:8787".parse().unwrap(), &s).is_ok());
        assert!(check_bind("[::1]:8787".parse().unwrap(), &s).is_ok());
        assert!(check_bind("0.0.0.0:8787".parse().unwrap(), &s).is_err());
        s.allow_remote = true;
        assert!(check_bind("0.0.0.0:8787".parse().unwrap(), &s).is_err());
        s.access_token = "secret".into();
        assert!(check_bind("0.0.0.0:8787".parse().unwrap(), &s).is_ok());
    }
}
