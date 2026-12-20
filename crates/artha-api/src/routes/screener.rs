//! Screener and inference endpoints (docs/04 §5).

use super::{Ok200, ok, resolve, symbol_of, universe};
use crate::dto::{ScreenerRow, ScreenerSnapshot};
use crate::envelope::Envelope;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::{Path, Query};
use crate::rows::{RowSource, screener_rows};
use crate::state::AppState;
use artha_core::inference::{InferenceResult, MarketRegime};
use artha_core::screener::Tag;
use artha_core::time::Ts;
use artha_store::TimeRange;
use axum::extract::State;
use serde::Deserialize;
use std::collections::BTreeSet;

/// `GET …/screener` filters.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ScreenerQuery {
    /// Only eligible (true) or only rejected (false) candidates.
    pub eligible: Option<bool>,
    /// Only candidates with this tag.
    pub tag: Option<Tag>,
    /// At most this many rows.
    pub limit: Option<usize>,
}

/// `?from=&to=` of the history endpoints.
#[derive(Debug, Clone, Copy, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RangeQuery {
    /// Earliest time (inclusive).
    pub from: Option<Ts>,
    /// Latest time (inclusive).
    pub to: Option<Ts>,
}

impl RangeQuery {
    /// The store's time range.
    pub fn range(self) -> TimeRange {
        TimeRange {
            from: self.from,
            to: self.to,
        }
    }
}

/// The latest scan as screener rows.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/screener", tag = "screener",
    params(("run_id" = String, Path, description = "Run id or `current`"), ScreenerQuery),
    responses((status = 200, description = "Latest scan", body = Envelope<ScreenerSnapshot>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn screener(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(q): Query<ScreenerQuery>,
) -> ApiResult<Ok200<ScreenerSnapshot>> {
    let ctx = resolve(&state, &run_id).await?;
    let (as_of, mut rows): (Option<Ts>, Vec<ScreenerRow>) =
        if let (Some(a), Some(snap)) = (&ctx.active, ctx.snapshot()) {
            let rows = a.with_bars(|b| screener_rows(&snap.candidates, &RowSource::active(&snap, Some(b))));
            (snap.last_scan, rows)
        } else {
            let id = ctx.id().clone();
            let scan = state.0.readers.read(move |r| r.screener_at(&id, None)).await?;
            let id = ctx.id().clone();
            let positions = state.0.readers.read(move |r| r.positions(&id)).await?;
            let u = universe(&state, &ctx).await?;
            let src = RowSource {
                universe: &u,
                features: None,
                inference: None,
                plan_symbols: None,
                position_symbols: positions.iter().map(|p| p.symbol).collect::<BTreeSet<_>>(),
                bars: None,
            };
            match scan {
                Some(s) => (Some(s.as_of), screener_rows(&s.candidates, &src)),
                None => (None, Vec::new()),
            }
        };
    rows.retain(|r| {
        q.eligible.is_none_or(|e| r.candidate.eligible == e)
            && q.tag.is_none_or(|t| r.candidate.tags.contains(&t))
    });
    if let Some(n) = q.limit {
        rows.truncate(n.min(artha_store::MAX_LIMIT as usize));
    }
    Ok(ok(
        ScreenerSnapshot {
            as_of,
            candidates: rows,
        },
        ctx.meta(),
    ))
}

/// Times of the stored scans, oldest first (for scrubbing).
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/screener/history", tag = "screener",
    params(("run_id" = String, Path, description = "Run id or `current`"), RangeQuery),
    responses((status = 200, description = "Scan times", body = Envelope<Vec<Ts>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn screener_history(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(q): Query<RangeQuery>,
) -> ApiResult<Ok200<Vec<Ts>>> {
    let ctx = resolve(&state, &run_id).await?;
    let id = ctx.id().clone();
    let times = state
        .0
        .readers
        .read(move |r| r.screener_times(&id, q.range()))
        .await?;
    Ok(ok(times, ctx.meta()))
}

/// The current market regime.
///
/// The state probabilities are a filtered model posterior, not calibrated frequencies: they carry no
/// calibration status (docs/04 §5).
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/regime", tag = "screener",
    params(("run_id" = String, Path, description = "Run id or `current`")),
    responses((status = 200, description = "Market regime (a filtered model posterior; no calibration status)", body = Envelope<MarketRegime>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn regime(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> ApiResult<Ok200<MarketRegime>> {
    let ctx = resolve(&state, &run_id).await?;
    let r = if let Some(s) = ctx.snapshot() {
        s.regime.clone()
    } else {
        let id = ctx.id().clone();
        state
            .0
            .readers
            .read(move |r| r.regime_latest(&id))
            .await?
            .ok_or_else(|| ApiError::not_found("no regime stored for this run"))?
    };
    Ok(ok(r, ctx.meta()))
}

/// Stored market regimes, one per scan, oldest first.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/regime/history", tag = "screener",
    params(("run_id" = String, Path, description = "Run id or `current`"), RangeQuery),
    responses((status = 200, description = "Regime history (filtered model posteriors; no calibration status)", body = Envelope<Vec<MarketRegime>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn regime_history(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(q): Query<RangeQuery>,
) -> ApiResult<Ok200<Vec<MarketRegime>>> {
    let ctx = resolve(&state, &run_id).await?;
    let id = ctx.id().clone();
    let list = state
        .0
        .readers
        .read(move |r| r.regime_history(&id, q.range()))
        .await?;
    Ok(ok(list, ctx.meta()))
}

/// The latest inference of one symbol.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/symbols/{ticker}/inference", tag = "screener",
    params(("run_id" = String, Path, description = "Run id or `current`"), ("ticker" = String, Path, description = "Ticker")),
    responses((status = 200, description = "Inference", body = Envelope<InferenceResult>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn inference(
    State(state): State<AppState>,
    Path((run_id, ticker)): Path<(String, String)>,
) -> ApiResult<Ok200<InferenceResult>> {
    let ctx = resolve(&state, &run_id).await?;
    let u = universe(&state, &ctx).await?;
    let s = symbol_of(&u, &ticker)?;
    let inf = if let Some(snap) = ctx.snapshot() {
        snap.inference_of(s).cloned()
    } else {
        let id = ctx.id().clone();
        state.0.readers.read(move |r| r.inference_latest(&id, s)).await?
    };
    let inf = inf.ok_or_else(|| ApiError::not_found(format!("no inference for {ticker} yet")))?;
    Ok(ok(inf, ctx.meta()))
}

/// Stored inference of one symbol, oldest first (the probability pane).
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/symbols/{ticker}/inference/history", tag = "screener",
    params(("run_id" = String, Path, description = "Run id or `current`"), ("ticker" = String, Path, description = "Ticker"), RangeQuery),
    responses((status = 200, description = "Inference history", body = Envelope<Vec<InferenceResult>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn inference_history(
    State(state): State<AppState>,
    Path((run_id, ticker)): Path<(String, String)>,
    Query(q): Query<RangeQuery>,
) -> ApiResult<Ok200<Vec<InferenceResult>>> {
    let ctx = resolve(&state, &run_id).await?;
    let u = universe(&state, &ctx).await?;
    let s = symbol_of(&u, &ticker)?;
    let id = ctx.id().clone();
    let list = state
        .0
        .readers
        .read(move |r| r.inference_history(&id, s, q.range()))
        .await?;
    Ok(ok(list, ctx.meta()))
}
