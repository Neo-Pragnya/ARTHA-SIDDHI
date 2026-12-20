//! Runs and the clock (docs/04 §3).

use super::{Ok200, RunCtx, ok, resolve};
use crate::driver::{self, DriverMsg};
use crate::dto::{ClockAction, ClockCommand, ClockState, CreateRunBody, Deleted, SPEEDS};
use crate::envelope::{CommandAck, Envelope, Meta, PageQuery};
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::Json;
use crate::extract::{Path, Query};
use crate::items::RunListItem;
use crate::state::{AppState, RunOverrides, new_run_info};
use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::run::{RunInfo, RunMode, RunStatus};
use artha_core::time::Session;
use artha_store::RunFilter;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use std::sync::Arc;

/// `GET /runs` filters.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RunsQuery {
    /// `paper` or `backtest`.
    pub mode: Option<RunMode>,
    /// Status.
    pub status: Option<RunStatus>,
}

/// List runs, newest first.
#[utoipa::path(get, path = "/api/v1/runs", tag = "runs", params(RunsQuery, PageQuery),
    responses((status = 200, description = "Runs with their headline result", body = Envelope<Vec<RunListItem>>),
              (status = "default", description = "Error", body = ErrorBody)))]
pub async fn list_runs(
    State(state): State<AppState>,
    Query(q): Query<RunsQuery>,
    Query(p): Query<PageQuery>,
) -> ApiResult<Ok200<Vec<RunListItem>>> {
    let filter = RunFilter {
        mode: q.mode,
        status: q.status,
    };
    let page = p.page();
    let (mut res, latest) = state
        .0
        .readers
        .read(move |r| {
            let res = r.runs(&filter, &page)?;
            let latest = res
                .items
                .iter()
                .map(|i| r.summary_latest(&i.config.id))
                .collect::<Result<Vec<_>, _>>()?;
            Ok((res, latest))
        })
        .await?;
    if let Some(a) = state.active() {
        let s = a.snapshot();
        for info in &mut res.items {
            if info.config.id == a.config.id {
                info.status = s.clock.status;
                info.clock = s.clock.now;
                info.sessions_done = s.clock.sessions_done;
                info.last_seq = s.last_seq;
            }
        }
    }
    let items = res
        .items
        .into_iter()
        .zip(latest)
        .map(|(info, last)| RunListItem {
            info,
            net_pnl: last.as_ref().map(|d| d.summary.equity - d.summary.start_equity),
            trades: last.as_ref().map(|d| d.summary.overall.trades),
        })
        .collect();
    Ok(ok(items, Meta::system().cursor(res.next_cursor).total(res.total)))
}

/// Create a run. A paper run becomes the active run (409 while another one can still step).
#[utoipa::path(post, path = "/api/v1/runs", tag = "runs", request_body = CreateRunBody,
    responses((status = 201, description = "The new run", body = Envelope<RunInfo>),
              (status = "default", description = "Error", body = ErrorBody)))]
pub async fn create_run(
    State(state): State<AppState>,
    Json(body): Json<CreateRunBody>,
) -> ApiResult<(StatusCode, Ok200<RunInfo>)> {
    let _guard = state.0.create_lock.lock().await;
    if body.mode == RunMode::Paper && state.active().is_some_and(|a| a.is_live()) {
        return Err(ApiError::conflict("a paper run is already active; stop it first"));
    }
    let overrides = RunOverrides {
        market: body.market.clone(),
        policy: body.policy.clone(),
        strategies: body.strategies.clone(),
        siddhi: body.siddhi.clone(),
        screener: body.screener.clone(),
        burn_in_sessions: body.burn_in_sessions,
        preset: body.preset,
        market_preset: body.market_preset,
        sets: Vec::new(),
    };
    let cfg = state.0.defaults.config(
        state.next_run_id(),
        body.mode,
        body.seed,
        body.sessions,
        body.start_day,
        body.starting_cash,
        body.label.clone(),
        &overrides,
    )?;
    let status = if body.mode == RunMode::Paper {
        RunStatus::Created
    } else {
        RunStatus::Running
    };
    let info = new_run_info(cfg.clone(), status);
    match body.mode {
        RunMode::Paper => {
            let stored = info.clone();
            state.store().call(move |w| w.create_run(&stored)).await??;
            let st = state.clone();
            let c = cfg.clone();
            let started =
                tokio::task::spawn_blocking(move || driver::start(c, st.store().clone(), st.0.hub.clone()))
                    .await
                    .map_err(|e| ApiError::internal(format!("run start failed: {e}")))
                    .and_then(|r| r);
            let active = match started {
                Ok(a) => a,
                Err(e) => {
                    let id = cfg.id.clone();
                    let _ = state
                        .store()
                        .call(move |w| w.set_run_status(&id, RunStatus::Failed))
                        .await;
                    return Err(e);
                }
            };
            if let Some(prev) = state.0.active.swap(Some(Arc::clone(&active)))
                && let Some(r) = prev.snapshot().truth_report.clone()
            {
                state.0.truth_reports.lock().insert(prev.config.id.clone(), r);
            }
            let _ = state.0.hub.send(crate::hub::HubMsg::Reset);
        }
        RunMode::Backtest => {
            let stored = info.clone();
            state.store().call(move |w| w.create_run(&stored)).await??;
            let store = state.store().clone();
            std::thread::Builder::new()
                .name(format!("artha-run-{}", cfg.id))
                .spawn(move || {
                    let _ = crate::backtest::run_stored(&store, &cfg);
                })
                .map_err(|e| ApiError::internal(e.to_string()))?;
        }
    }
    let meta = Meta::run(&info.config.id, info.config.mode, None);
    Ok((StatusCode::CREATED, ok(info, meta)))
}

/// One run.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}", tag = "runs",
    params(("run_id" = String, Path, description = "Run id or `current`")),
    responses((status = 200, description = "The run", body = Envelope<RunInfo>),
              (status = "default", description = "Error", body = ErrorBody)))]
pub async fn get_run(State(state): State<AppState>, Path(run_id): Path<String>) -> ApiResult<Ok200<RunInfo>> {
    let ctx = resolve(&state, &run_id).await?;
    let meta = ctx.meta();
    Ok(ok(ctx.info, meta))
}

/// Delete a stored run that is not active.
#[utoipa::path(delete, path = "/api/v1/runs/{run_id}", tag = "runs",
    params(("run_id" = String, Path, description = "Run id")),
    responses((status = 200, description = "Deleted", body = Envelope<Deleted>),
              (status = "default", description = "Error", body = ErrorBody)))]
pub async fn delete_run(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> ApiResult<Ok200<Deleted>> {
    let ctx = resolve(&state, &run_id).await?;
    if let Some(a) = &ctx.active {
        if a.is_live() {
            return Err(ApiError::conflict(
                "the run is active; stop it before deleting it",
            ));
        }
        state.0.active.store(None);
    }
    if ctx.info.config.mode == RunMode::Backtest && ctx.info.status == RunStatus::Running {
        return Err(ApiError::conflict("the run is still running"));
    }
    let id = ctx.id().clone();
    let rid = id.clone();
    state.store().call(move |w| w.delete_run(&rid)).await??;
    state.0.truth_reports.lock().remove(&id);
    Ok(ok(
        Deleted {
            deleted: id.to_string(),
        },
        Meta::system(),
    ))
}

/// Clock control: play, pause, step, stop. Applied by the driver at once (step: through the next unit).
#[utoipa::path(post, path = "/api/v1/runs/{run_id}/clock", tag = "runs", request_body = ClockCommand,
    params(("run_id" = String, Path, description = "Run id or `current`")),
    responses((status = 202, description = "Accepted", body = Envelope<CommandAck>),
              (status = "default", description = "Error", body = ErrorBody)))]
pub async fn post_clock(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Json(cmd): Json<ClockCommand>,
) -> ApiResult<(StatusCode, Ok200<CommandAck>)> {
    if let Some(s) = cmd.speed
        && !SPEEDS.contains(&s)
    {
        return Err(ApiError::unprocessable(format!(
            "speed must be one of {SPEEDS:?}"
        )));
    }
    if cmd.action == ClockAction::Step && cmd.speed.is_some() {
        return Err(ApiError::unprocessable("step takes no speed"));
    }
    let ctx = resolve(&state, &run_id).await?;
    let run = ctx.live()?;
    let applies_after = run.snapshot().clock.now;
    run.send(DriverMsg::Clock(cmd))?;
    Ok((
        StatusCode::ACCEPTED,
        ok(
            CommandAck {
                accepted: true,
                applies_after,
            },
            ctx.meta(),
        ),
    ))
}

/// Clock state.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/clock", tag = "runs",
    params(("run_id" = String, Path, description = "Run id or `current`")),
    responses((status = 200, description = "Clock state", body = Envelope<ClockState>),
              (status = "default", description = "Error", body = ErrorBody)))]
pub async fn get_clock(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> ApiResult<Ok200<ClockState>> {
    let ctx = resolve(&state, &run_id).await?;
    let clock = clock_of(&ctx);
    Ok(ok(clock, ctx.meta()))
}

/// The clock of a run: the snapshot's for the active run, else from the stored record.
pub fn clock_of(ctx: &RunCtx) -> ClockState {
    if let Some(s) = ctx.snapshot() {
        return s.clock.clone();
    }
    let cal = UsEquityCalendar;
    let now = ctx.info.clock;
    ClockState {
        now,
        speed: 0,
        paused: true,
        day: now.map(|t| cal.trading_day_of(t)),
        session: now.map_or(Session::Closed, |t| cal.session_at(t)),
        bucket: now.and_then(|t| cal.bucket_at(t, &ctx.info.config.policy.buckets)),
        minute_of_session: now.and_then(|t| cal.minute_of_session(t)),
        sessions_done: ctx.info.sessions_done,
        sessions: ctx.info.config.sessions,
        status: ctx.info.status,
    }
}
