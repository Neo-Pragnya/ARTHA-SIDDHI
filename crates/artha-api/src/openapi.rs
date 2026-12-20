//! The OpenAPI document generated from the Rust types (`artha openapi > web/openapi.json`).

use crate::routes::{backtests, cases, evaluation, market, plans, portfolio, runs, screener, system};
use std::sync::OnceLock;
use utoipa::OpenApi;

/// The API description; every endpoint of docs/04 is listed in `paths`.
#[derive(OpenApi)]
#[openapi(
    info(
        title = "ARTHA SIDDHI API",
        description = "Research and paper trading on a synthetic market (docs/04). No live trading. \
Every response carries `meta.synthetic = true`. The WebSocket at `/ws` is described in docs/04 §9; \
its payload schemas (`ClockState`, `ScreenerSnapshot`, `SymbolLive`, `AlertData`) are listed under components.",
        license(name = "UNLICENSED")
    ),
    paths(
        system::health, system::meta, system::metrics, system::config_defaults, system::config_keys, system::openapi_json,
        runs::list_runs, runs::create_run, runs::get_run, runs::delete_run, runs::post_clock, runs::get_clock,
        market::symbols, market::symbol, market::bars, market::indicators, market::features, market::catalysts, market::halts,
        screener::screener, screener::screener_history, screener::regime, screener::regime_history,
        screener::inference, screener::inference_history,
        plans::plans, plans::plan, plans::abstentions, plans::decisions, plans::policy, plans::kill_switch,
        plans::strategies, plans::set_strategy,
        portfolio::portfolio, portfolio::portfolio_history, portfolio::positions, portfolio::close_position,
        portfolio::ledger, portfolio::orders, portfolio::order, portfolio::place_order, portfolio::cancel_order,
        portfolio::fills,
        evaluation::trades, evaluation::evaluation, evaluation::groups, evaluation::calibration,
        evaluation::truth_report, evaluation::truth_symbol,
        backtests::create_backtest, backtests::list_backtests, backtests::get_backtest, backtests::delete_backtest,
        backtests::compare, backtests::get_sweep,
        cases::list_cases, cases::get_case, cases::run_case,
    ),
    components(schemas(
        crate::error::ErrorBody,
        crate::dto::ClockState,
        crate::dto::ScreenerSnapshot,
        crate::dto::SymbolLive,
        crate::dto::AlertData,
        artha_core::market::Bar,
        artha_core::ledger::PortfolioSnapshot,
        artha_core::inference::MarketRegime,
        artha_core::events::OutputEvent,
        // Query-parameter enums: referenced by the parameters above, so they must be defined.
        artha_core::time::Timeframe,
        crate::routes::portfolio::Every,
        crate::routes::evaluation::GroupKey,
        crate::routes::plans::ShadowQuery,
    )),
    tags(
        (name = "system", description = "Health, metadata, metrics, defaults, the contract"),
        (name = "runs", description = "Runs and the virtual clock"),
        (name = "market", description = "Symbols, bars, indicators, features, catalysts, halts"),
        (name = "screener", description = "Screener, regime and inference"),
        (name = "plans", description = "Plans, decisions, policy, kill switch, strategies"),
        (name = "portfolio", description = "Portfolio, positions, ledger, orders, fills"),
        (name = "evaluation", description = "Trades, evaluation, calibration, truth"),
        (name = "backtests", description = "Multi-seed backtests, sweeps and paired comparisons"),
        (name = "cases", description = "The case library: worked examples that are also tests"),
    )
)]
pub struct ApiDoc;

/// The OpenAPI document as pretty JSON (generated once per process).
pub fn document() -> String {
    static DOC: OnceLock<String> = OnceLock::new();
    DOC.get_or_init(|| {
        let mut doc = ApiDoc::openapi()
            .to_pretty_json()
            .unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"));
        doc.push('\n');
        doc
    })
    .clone()
}
