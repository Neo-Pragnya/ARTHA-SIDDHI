//! Backtests (docs/04 §8): queued on the worker pool, reports stored.

use super::{Ok200, ok};
use crate::backtest::{BacktestPlan, report_id};
use crate::dto::{BacktestCreated, BacktestListItem, CreateBacktestBody, Deleted};
use crate::envelope::{Envelope, Meta, PageQuery};
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::Json;
use crate::extract::{Path, Query};
use crate::state::{AppState, RunOverrides};
use artha_core::eval::BacktestReport;
use artha_core::run::RunMode;
use axum::extract::State;
use axum::http::StatusCode;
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
    let overrides = RunOverrides {
        market: body.market,
        policy: body.policy,
        strategies: body.strategies,
        siddhi: body.siddhi,
        screener: body.screener,
        burn_in_sessions: body.burn_in_sessions,
        preset: body.preset,
        market_preset: body.market_preset,
        sets: Vec::new(),
    };
    let mut configs = Vec::with_capacity(seeds.len());
    for seed in seeds {
        configs.push(state.0.defaults.config(
            state.next_run_id(),
            RunMode::Backtest,
            seed,
            body.sessions,
            body.start_day,
            body.starting_cash,
            body.label.clone(),
            &overrides,
        )?);
    }
    let rid = report_id(
        u64::try_from(crate::envelope::wall_now().0).unwrap_or(0) << 8
            | (state.0.run_seq.fetch_add(1, Ordering::Relaxed) & 0xff),
    );
    let plan = BacktestPlan {
        report_id: rid.clone(),
        label: body.label,
        configs,
        keep_events: false,
    };
    state
        .0
        .backtests
        .submit(plan, state.store().clone(), state.options().data_dir.clone())?;
    Ok((
        StatusCode::ACCEPTED,
        ok(BacktestCreated { report_id: rid }, Meta::system()),
    ))
}

/// Backtests with status and headline numbers, newest first (queued and running ones first).
#[utoipa::path(get, path = "/api/v1/backtests", tag = "backtests", params(PageQuery),
    responses((status = 200, description = "Backtests", body = Envelope<Vec<BacktestListItem>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn list_backtests(
    State(state): State<AppState>,
    Query(p): Query<PageQuery>,
) -> ApiResult<Ok200<Vec<BacktestListItem>>> {
    let page = p.page();
    let first_page = page.cursor.is_none();
    let res = state.0.readers.read(move |r| r.reports(&page)).await?;
    let jobs = state.0.backtests.jobs();
    let mut items: Vec<BacktestListItem> = Vec::new();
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
    Ok(ok(items, Meta::system().cursor(res.next_cursor)))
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
