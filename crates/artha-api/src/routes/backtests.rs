//! Backtests (docs/04 §8): queued on the worker pool, reports stored.

use super::{Ok200, ok};
use crate::backtest::{
    BacktestPlan, SweepHead, SweepSummary, compare_reports, read_sweep_file, report_id, sweep_id,
};
use crate::dto::{BacktestCreated, BacktestListItem, CreateBacktestBody, Deleted};
use crate::envelope::{Envelope, Meta, PageQuery};
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::Json;
use crate::extract::{Path, Query};
use crate::state::{AppState, RunOverrides};
use artha_core::eval::{BacktestReport, Comparison};
use artha_core::run::RunMode;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use std::sync::atomic::Ordering;

/// Most seeds one backtest may have.
pub const MAX_SEEDS: usize = 1000;

/// Queue a multi-seed backtest.
#[utoipa::path(post, path = "/api/v1/backtests", tag = "backtests", request_body = CreateBacktestBody,
    responses((status = 202, description = "Queued", body = Envelope<BacktestCreated>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn create_backtest(
    State(state): State<AppState>,
    Json(body): Json<CreateBacktestBody>,
) -> ApiResult<(StatusCode, Ok200<BacktestCreated>)> {
    let seeds = body.seeds.seeds();
    if seeds.is_empty() || seeds.len() > MAX_SEEDS {
        return Err(ApiError::unprocessable(format!(
            "between 1 and {MAX_SEEDS} seeds"
        )));
    }
    let mut base_sets: Vec<crate::methods::Set> = Vec::new();
    if let Some(ids) = &body.enable_only {
        base_sets.extend(crate::methods::only_strategies(&state.0.defaults, ids)?);
    }
    if let Some(set) = &body.set {
        base_sets.extend(set.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
    let sweeps: Vec<(String, Vec<serde_json::Value>)> =
        body.sweep.clone().unwrap_or_default().into_iter().collect();
    if sweeps.iter().any(|(_, v)| v.is_empty()) {
        return Err(ApiError::unprocessable(
            "every swept key needs at least one value",
        ));
    }
    let points = crate::methods::grid(&sweeps)?;
    if points.len() * seeds.len() > MAX_SEEDS {
        return Err(ApiError::unprocessable(format!(
            "points x seeds is {}; at most {MAX_SEEDS}",
            points.len() * seeds.len()
        )));
    }
    let stamp = u64::try_from(crate::envelope::wall_now().0).unwrap_or(0) << 16
        | (state.0.run_seq.fetch_add(1, Ordering::Relaxed) & 0xff) << 8;
    let mut plans = Vec::with_capacity(points.len());
    for (p, point) in points.iter().enumerate() {
        let mut sets = base_sets.clone();
        sets.extend(point.iter().cloned());
        let overrides = RunOverrides {
            market: body.market.clone(),
            policy: body.policy.clone(),
            strategies: body.strategies.clone(),
            siddhi: body.siddhi.clone(),
            screener: body.screener.clone(),
            burn_in_sessions: body.burn_in_sessions,
            preset: body.preset,
            market_preset: body.market_preset,
            sets,
        };
        let mut configs = Vec::with_capacity(seeds.len());
        for seed in &seeds {
            configs.push(state.0.defaults.config(
                state.next_run_id(),
                RunMode::Backtest,
                *seed,
                body.sessions,
                body.start_day,
                body.starting_cash,
                body.label.clone(),
                &overrides,
            )?);
        }
        plans.push(BacktestPlan {
            report_id: report_id(stamp + p as u64),
            label: body.label.clone(),
            configs,
            keep_events: body.keep_events,
        });
    }
    let report_ids: Vec<String> = plans.iter().map(|p| p.report_id.clone()).collect();
    let head = (!sweeps.is_empty()).then(|| SweepHead {
        sweep_id: sweep_id(stamp | 0xff),
        label: body.label.clone(),
        keys: sweeps.iter().map(|(k, _)| k.clone()).collect(),
        points,
    });
    let sweep = head.as_ref().map(|h| h.sweep_id.clone());
    state.0.backtests.submit_sweep(
        plans,
        head,
        state.store().clone(),
        state.options().data_dir.clone(),
    )?;
    Ok((
        StatusCode::ACCEPTED,
        ok(
            BacktestCreated {
                report_id: report_ids[0].clone(),
                report_ids,
                sweep_id: sweep,
            },
            Meta::system(),
        ),
    ))
}

/// `GET /backtests/compare` parameters.
#[derive(Debug, Clone, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CompareQuery {
    /// Report A (the baseline).
    pub a: String,
    /// Report B (differences are B − A).
    pub b: String,
    /// Compare as two independent samples instead of seed by seed.
    #[serde(default)]
    pub unpaired: bool,
}

/// Compare two reports seed by seed (refused unless both ran the same seeds, sessions, first day,
/// burn-in and market settings; `unpaired=true` compares them as independent samples).
#[utoipa::path(get, path = "/api/v1/backtests/compare", tag = "backtests", params(CompareQuery),
    responses((status = 200, description = "Comparison", body = Envelope<Comparison>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn compare(
    State(state): State<AppState>,
    Query(q): Query<CompareQuery>,
) -> ApiResult<Ok200<Comparison>> {
    let c = state
        .0
        .readers
        .read(move |r| Ok(compare_reports(r, &q.a, &q.b, !q.unpaired)))
        .await??;
    Ok(ok(c, Meta::system()))
}

/// The summary of a sweep once every point is done (404 before: its reports are listed by
/// `GET /backtests` while they run).
#[utoipa::path(get, path = "/api/v1/backtests/sweeps/{sweep_id}", tag = "backtests",
    params(("sweep_id" = String, Path, description = "Sweep id")),
    responses((status = 200, description = "Sweep", body = Envelope<SweepSummary>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn get_sweep(
    State(state): State<AppState>,
    Path(sweep_id): Path<String>,
) -> ApiResult<Ok200<SweepSummary>> {
    match read_sweep_file(&state.options().data_dir, &sweep_id)? {
        Some(s) => Ok(ok(s, Meta::system())),
        None => Err(ApiError::not_found(format!(
            "sweep {sweep_id} not found (or not finished: its reports are listed by GET /backtests)"
        ))),
    }
}

/// Backtests with status and headline numbers, newest first (queued and running ones first).
#[utoipa::path(get, path = "/api/v1/backtests", tag = "backtests", params(PageQuery),
    responses((status = 200, description = "Backtests", body = Envelope<Vec<BacktestListItem>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn list_backtests(
    State(state): State<AppState>,
    Query(p): Query<PageQuery>,
) -> ApiResult<Ok200<Vec<BacktestListItem>>> {
    let page = p.page();
    let first_page = page.cursor.is_none() && page.offset.unwrap_or(0) == 0;
    let res = state.0.readers.read(move |r| r.reports(&page)).await?;
    let jobs = state.0.backtests.jobs();
    let mut items: Vec<BacktestListItem> = Vec::new();
    // Queued, running and failed backtests have no stored report: they lead the first page and
    // count in the total.
    let unstored = jobs.values().filter(|j| j.status != "completed").count() as u64;
    if first_page {
        for (id, j) in jobs.iter().rev() {
            if j.status != "completed" && !res.items.iter().any(|r| &r.report_id == id) {
                items.push(BacktestListItem {
                    report_id: id.clone(),
                    label: j.label.clone(),
                    status: j.status.clone(),
                    seeds: j.seeds,
                    seeds_total: j.seeds,
                    seeds_done: j.done.load(Ordering::Relaxed),
                    net_median: None,
                    expectancy_r: None,
                    error: j.error.clone(),
                });
            }
        }
    }
    items.extend(res.items.iter().map(|r| BacktestListItem {
        report_id: r.report_id.clone(),
        label: r.label.clone(),
        status: r.status.clone(),
        seeds: r.seeds.len() as u32,
        seeds_total: r.seeds.len() as u32,
        seeds_done: r.seeds.len() as u32,
        net_median: Some(r.net_return.median),
        expectancy_r: r.pooled.overall.expectancy_r,
        error: None,
    }));
    Ok(ok(
        items,
        Meta::system().cursor(res.next_cursor).total(res.total + unstored),
    ))
}

/// One backtest report (409 while it is still running).
#[utoipa::path(get, path = "/api/v1/backtests/{report_id}", tag = "backtests",
    params(("report_id" = String, Path, description = "Report id")),
    responses((status = 200, description = "Report", body = Envelope<BacktestReport>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn get_backtest(
    State(state): State<AppState>,
    Path(report_id): Path<String>,
) -> ApiResult<Ok200<BacktestReport>> {
    let id = report_id.clone();
    if let Some(r) = state.0.readers.read(move |r| r.report(&id)).await? {
        return Ok(ok(r, Meta::system()));
    }
    match state.0.backtests.jobs().get(&report_id) {
        Some(j) if j.status == "failed" => Err(ApiError::internal(format!(
            "backtest failed: {}",
            j.error.clone().unwrap_or_default()
        ))),
        Some(j) => Err(ApiError::conflict("the backtest is still running").with_details(
            serde_json::json!({ "seeds": j.seeds, "seeds_done": j.done.load(Ordering::Relaxed) }),
        )),
        None => Err(ApiError::not_found(format!("report {report_id} not found"))),
    }
}

/// Remove a report and its runs.
#[utoipa::path(delete, path = "/api/v1/backtests/{report_id}", tag = "backtests",
    params(("report_id" = String, Path, description = "Report id")),
    responses((status = 200, description = "Deleted", body = Envelope<Deleted>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn delete_backtest(
    State(state): State<AppState>,
    Path(report_id): Path<String>,
) -> ApiResult<Ok200<Deleted>> {
    state.0.backtests.forget(&report_id)?;
    let id = report_id.clone();
    state.store().call(move |w| w.delete_report(&id, true)).await??;
    let dir = state.options().data_dir.join("runs").join(&report_id);
    if dir.starts_with(&state.options().data_dir)
        && report_id.starts_with("bt_")
        && !report_id.contains(['/', '\\', '.'])
    {
        let _ = std::fs::remove_dir_all(dir);
    }
    Ok(ok(Deleted { deleted: report_id }, Meta::system()))
}
