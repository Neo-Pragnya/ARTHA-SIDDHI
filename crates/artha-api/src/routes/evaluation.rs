//! Evaluation and truth endpoints (docs/04 §8). Results are on a synthetic market.

use super::{Ok200, ok, resolve, symbol_filter, symbol_of, universe};
use crate::driver::DriverMsg;
use crate::envelope::{Envelope, PageQuery};
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::{Path, Query};
use crate::items::TradeItem;
use crate::state::AppState;
use artha_core::eval::{CalibrationReport, EvalSummary, GroupStats, TruthReport};
use artha_core::run::RunMode;
use artha_core::time::{BucketId, TradingDay};
use artha_core::trade::ExitReason;
use artha_core::truth::TruthSymbolDay;
use artha_eval::GroupBy;
use artha_store::TradeFilter;
use axum::extract::State;
use serde::Deserialize;
use std::collections::BTreeMap;

/// `GET …/trades` filters.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TradesQuery {
    /// Strategy id.
    pub strategy: Option<String>,
    /// Bucket.
    pub bucket: Option<BucketId>,
    /// Exit reason.
    pub exit_reason: Option<ExitReason>,
    /// Ticker.
    pub symbol: Option<String>,
}

/// Grouping keys of `GET …/evaluation/groups`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum GroupKey {
    /// Strategy id.
    Strategy,
    /// Bucket.
    Bucket,
    /// Regime at entry.
    Regime,
    /// Thesis.
    Thesis,
    /// Exit reason.
    ExitReason,
    /// Session of the exit.
    Day,
}

/// `GET …/evaluation/groups` parameters.
#[derive(Debug, Clone, Copy, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct GroupsQuery {
    /// Grouping key (default `strategy`).
    pub by: Option<GroupKey>,
}

/// `GET …/truth/symbols/{ticker}` parameters.
#[derive(Debug, Clone, Copy, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TruthQuery {
    /// Trading day (default: the last closed session).
    pub day: Option<TradingDay>,
    /// Reveal a day the clock has not passed (paper runs only; marks the run `truth_revealed`).
    pub reveal: Option<bool>,
}

/// Closed trades, newest first.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/trades", tag = "evaluation",
    params(("run_id" = String, Path, description = "Run id or `current`"), TradesQuery, PageQuery),
    responses((status = 200, description = "Trades with ticker", body = Envelope<Vec<TradeItem>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn trades(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(q): Query<TradesQuery>,
    Query(p): Query<PageQuery>,
) -> ApiResult<Ok200<Vec<TradeItem>>> {
    let ctx = resolve(&state, &run_id).await?;
    let u = universe(&state, &ctx).await?;
    let f = TradeFilter {
        strategy: q.strategy,
        bucket: q.bucket,
        exit_reason: q.exit_reason,
        symbol: symbol_filter(&u, q.symbol.as_deref())?,
    };
    let (id, page) = (ctx.id().clone(), p.page());
    let res = state.0.readers.read(move |r| r.trades(&id, &f, &page)).await?;
    let items = res.items.into_iter().map(|t| TradeItem::new(&u, t)).collect();
    Ok(ok(items, ctx.meta().cursor(res.next_cursor).total(res.total)))
}

/// The run's evaluation so far.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/evaluation", tag = "evaluation",
    params(("run_id" = String, Path, description = "Run id or `current`")),
    responses((status = 200, description = "Evaluation summary", body = Envelope<EvalSummary>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn evaluation(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> ApiResult<Ok200<EvalSummary>> {
    let ctx = resolve(&state, &run_id).await?;
    let summary = if let Some(s) = ctx.snapshot() {
        (*s.evaluation).clone()
    } else {
        let id = ctx.id().clone();
        let latest = state.0.readers.read(move |r| r.summary_latest(&id)).await?;
        latest.map_or_else(
            || {
                EvalSummary::empty(
                    ctx.clock().unwrap_or(artha_core::time::Ts::EPOCH),
                    ctx.info.config.starting_cash,
                )
            },
            |d| d.summary,
        )
    };
    Ok(ok(summary, ctx.meta()))
}

/// Trade statistics per group.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/evaluation/groups", tag = "evaluation",
    params(("run_id" = String, Path, description = "Run id or `current`"), GroupsQuery),
    responses((status = 200, description = "Group statistics", body = Envelope<Vec<GroupStats>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn groups(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(q): Query<GroupsQuery>,
) -> ApiResult<Ok200<Vec<GroupStats>>> {
    let ctx = resolve(&state, &run_id).await?;
    let by = match q.by.unwrap_or(GroupKey::Strategy) {
        GroupKey::Strategy => GroupBy::Strategy,
        GroupKey::Bucket => GroupBy::Bucket,
        GroupKey::Regime => GroupBy::Regime,
        GroupKey::Thesis => GroupBy::Thesis,
        GroupKey::ExitReason => GroupBy::ExitReason,
        GroupKey::Day => GroupBy::Session,
    };
    let id = ctx.id().clone();
    let (trades, days) = state
        .0
        .readers
        .read(move |r| {
            let trades = r.trades_all(&id)?;
            let days: Vec<TradingDay> = r.summaries(&id)?.into_iter().map(|d| d.day).collect();
            Ok((trades, days))
        })
        .await?;
    let stats = artha_eval::groups(&trades, by, &days, ctx.info.config.seed);
    Ok(ok(stats, ctx.meta()))
}

/// Calibration of stated `P(target)` against shadow resolutions.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/evaluation/calibration", tag = "evaluation",
    params(("run_id" = String, Path, description = "Run id or `current`")),
    responses((status = 200, description = "Calibration report", body = Envelope<CalibrationReport>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn calibration(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> ApiResult<Ok200<CalibrationReport>> {
    let ctx = resolve(&state, &run_id).await?;
    let id = ctx.id().clone();
    let pairs = state
        .0
        .readers
        .read(move |r| {
            let plans: BTreeMap<_, _> = r.plans_all(&id)?.into_iter().map(|p| (p.id, p)).collect();
            Ok(r.resolutions_all(&id)?
                .into_iter()
                .filter_map(|res| plans.get(&res.plan).cloned().map(|p| (p, res)))
                .collect::<Vec<_>>())
        })
        .await?;
    Ok(ok(artha_eval::calibration(&pairs), ctx.meta()))
}

/// Inference scored against the hidden labels of the closed sessions (synthetic runs only).
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/truth/report", tag = "evaluation",
    params(("run_id" = String, Path, description = "Run id or `current`")),
    responses((status = 200, description = "Truth report", body = Envelope<TruthReport>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn truth_report(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> ApiResult<Ok200<TruthReport>> {
    let ctx = resolve(&state, &run_id).await?;
    let report = match ctx.snapshot() {
        Some(s) => s.truth_report.clone(),
        None => state.0.truth_reports.lock().get(ctx.id()).cloned(),
    };
    let report = report.ok_or_else(|| {
        ApiError::not_found("no truth report: no session has closed in this process for this run (backtest reports carry theirs)")
    })?;
    Ok(ok((*report).clone(), ctx.meta()))
}

/// The hidden labels of one symbol-day, only for days the clock has passed (409 otherwise, unless `reveal=true` in a paper run).
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/truth/symbols/{ticker}", tag = "evaluation",
    params(("run_id" = String, Path, description = "Run id or `current`"), ("ticker" = String, Path, description = "Ticker"), TruthQuery),
    responses((status = 200, description = "Truth labels", body = Envelope<TruthSymbolDay>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn truth_symbol(
    State(state): State<AppState>,
    Path((run_id, ticker)): Path<(String, String)>,
    Query(q): Query<TruthQuery>,
) -> ApiResult<Ok200<TruthSymbolDay>> {
    let ctx = resolve(&state, &run_id).await?;
    let u = universe(&state, &ctx).await?;
    let s = symbol_of(&u, &ticker)?;
    let id = ctx.id().clone();
    let days = state.0.readers.read(move |r| r.truth_days(&id)).await?;
    let Some(day) = q.day.or_else(|| days.last().copied()) else {
        return Err(ApiError::conflict("no session has closed yet"));
    };
    if days.contains(&day) {
        let id = ctx.id().clone();
        let t = state
            .0
            .readers
            .read(move |r| r.truth_symbol(&id, day, s))
            .await?
            .ok_or_else(|| ApiError::not_found(format!("no labels for {ticker} on {}", day.date())))?;
        return Ok(ok(t, ctx.meta()));
    }
    let live = ctx.active.as_ref().filter(|a| a.is_live());
    let Some(run) = live else {
        return Err(ApiError::not_found(format!(
            "no labels stored for {}",
            day.date()
        )));
    };
    if !(q.reveal.unwrap_or(false) && ctx.info.config.mode == RunMode::Paper) {
        return Err(ApiError::conflict(
            "the clock has not passed this day; add reveal=true to reveal it",
        ));
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    run.send(DriverMsg::Reveal(day, tx))?;
    let session = rx.await.map_err(|_| ApiError::conflict("the run has finished"))?;
    let t = session
        .and_then(|t| t.symbols.into_iter().find(|x| x.symbol == s))
        .ok_or_else(|| ApiError::not_found(format!("day {} is not part of this run yet", day.date())))?;
    Ok(ok(t, ctx.meta()))
}
