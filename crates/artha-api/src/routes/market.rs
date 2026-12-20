//! Market endpoints (docs/04 §4). Nothing later than the run's clock is returned: a bar is served
//! once it has closed, a halt's end once it has happened, a catalyst once it is published.

use super::{Ok200, RunCtx, ok, resolve, symbol_of, universe};
use crate::dto::{IndicatorSeriesBody, SymbolDetail};
use crate::envelope::Envelope;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::{Path, Query};
use crate::rows::change_pct;
use crate::state::AppState;
use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::features::FeatureSet;
use artha_core::market::{Bar, CatalystItem, Halt, Sector, SymbolInfo};
use artha_core::time::{MINUTE_MS, Timeframe, Ts};
use axum::extract::State;
use serde::Deserialize;
use siddhi_features::{IndicatorSeries, IndicatorSet};

/// Largest number of bars one request returns.
pub const MAX_BARS: usize = 20_000;

/// `GET …/symbols` filters.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SymbolsQuery {
    /// Case-insensitive substring of the ticker or name.
    pub query: Option<String>,
    /// Sector.
    pub sector: Option<Sector>,
}

/// `GET …/bars` and `…/indicators` parameters.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct BarsQuery {
    /// Timeframe (`1m` default, `5m`, `15m`, `1d`).
    pub tf: Option<Timeframe>,
    /// Earliest bar open time (inclusive).
    pub from: Option<Ts>,
    /// Latest bar open time (inclusive).
    pub to: Option<Ts>,
    /// At most this many bars, the latest ones.
    pub limit: Option<usize>,
    /// Indicator groups, comma separated, for `indicators` only (default: all): `vwap` → `vwap`;
    /// `ema` → `ema9`, `ema20`; `bands` → `bb_mid`, `bb_upper`, `bb_lower`; `atr` → `atr`;
    /// `rsi` → `rsi`; `volume` → `volume`; `rv_pace` → `rv_pace`.
    pub set: Option<String>,
}

/// `GET …/halts` filters.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct HaltsQuery {
    /// Only halts in force at the clock.
    pub active: Option<bool>,
}

/// The run's cut-off: its clock, or the first session's pre-market open before it started.
fn cutoff(ctx: &RunCtx) -> Ts {
    ctx.clock().unwrap_or_else(|| {
        UsEquityCalendar
            .session_bounds(ctx.info.config.start_day)
            .pre_open
    })
}

/// True when bar `b` of `tf` had closed at `cut`.
fn released(b: &Bar, tf: Timeframe, cut: Ts) -> bool {
    if let Some(m) = tf.minutes() {
        b.ts.plus_ms(i64::from(m) * MINUTE_MS) <= cut
    } else {
        let cal = UsEquityCalendar;
        cal.session_bounds(cal.trading_day_of(b.ts)).close <= cut
    }
}

/// The released bars of one symbol, oldest first.
async fn released_bars(state: &AppState, ctx: &RunCtx, ticker: &str, tf: Timeframe) -> ApiResult<Vec<Bar>> {
    let cut = cutoff(ctx);
    if let Some(a) = &ctx.active {
        let s = symbol_of(&a.universe, ticker)?;
        return Ok(a.with_bars(|b| {
            b.bars(s, tf)
                .iter()
                .copied()
                .filter(|b| released(b, tf, cut))
                .collect()
        }));
    }
    let data = state.0.regen.get(&ctx.info.config, ctx.sessions_seen()).await?;
    let s = symbol_of(&data.universe, ticker)?;
    Ok(data
        .bars(s, tf)
        .iter()
        .copied()
        .filter(|b| released(b, tf, cut))
        .collect())
}

/// Symbols of the run's universe.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/symbols", tag = "market", params(("run_id" = String, Path, description = "Run id or `current`"), SymbolsQuery),
    responses((status = 200, description = "Symbols", body = Envelope<Vec<SymbolInfo>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn symbols(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(q): Query<SymbolsQuery>,
) -> ApiResult<Ok200<Vec<SymbolInfo>>> {
    let ctx = resolve(&state, &run_id).await?;
    let u = universe(&state, &ctx).await?;
    let needle = q.query.as_deref().map(str::to_lowercase);
    let list = u
        .symbols
        .iter()
        .filter(|s| q.sector.is_none_or(|sec| s.sector == sec))
        .filter(|s| {
            needle
                .as_deref()
                .is_none_or(|n| s.ticker.to_lowercase().contains(n) || s.name.to_lowercase().contains(n))
        })
        .cloned()
        .collect();
    Ok(ok(list, ctx.meta()))
}

/// Profile, last price, day change, quality and current tags of one symbol.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/symbols/{ticker}", tag = "market",
    params(("run_id" = String, Path, description = "Run id or `current`"), ("ticker" = String, Path, description = "Ticker")),
    responses((status = 200, description = "Symbol", body = Envelope<SymbolDetail>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn symbol(
    State(state): State<AppState>,
    Path((run_id, ticker)): Path<(String, String)>,
) -> ApiResult<Ok200<SymbolDetail>> {
    let ctx = resolve(&state, &run_id).await?;
    let u = universe(&state, &ctx).await?;
    let s = symbol_of(&u, &ticker)?;
    let info = u
        .get(s)
        .cloned()
        .ok_or_else(|| ApiError::not_found("unknown symbol"))?;
    let snap = ctx.snapshot();
    let f = snap.as_ref().and_then(|x| x.features_of(s).cloned());
    let tags = snap
        .as_ref()
        .and_then(|x| {
            x.candidates
                .iter()
                .find(|c| c.symbol == s)
                .map(|c| c.tags.clone())
        })
        .unwrap_or_default();
    let last = match &f {
        Some(f) => f.intraday.last.or(f.daily.close),
        None => released_bars(&state, &ctx, &ticker, Timeframe::M1)
            .await?
            .last()
            .map(|b| b.c),
    };
    let detail = SymbolDetail {
        info,
        last,
        change_pct: f.as_ref().and_then(change_pct),
        quality: f.map(|f| f.quality),
        tags,
    };
    Ok(ok(detail, ctx.meta()))
}

fn window(mut bars: Vec<Bar>, q: &BarsQuery) -> Vec<Bar> {
    bars.retain(|b| q.from.is_none_or(|f| b.ts >= f) && q.to.is_none_or(|t| b.ts <= t));
    let limit = q.limit.unwrap_or(MAX_BARS).clamp(1, MAX_BARS);
    if bars.len() > limit {
        bars.drain(..bars.len() - limit);
    }
    bars
}

/// Completed bars, oldest first, never beyond the run's clock.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/symbols/{ticker}/bars", tag = "market",
    params(("run_id" = String, Path, description = "Run id or `current`"), ("ticker" = String, Path, description = "Ticker"), BarsQuery),
    responses((status = 200, description = "Bars", body = Envelope<Vec<Bar>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn bars(
    State(state): State<AppState>,
    Path((run_id, ticker)): Path<(String, String)>,
    Query(q): Query<BarsQuery>,
) -> ApiResult<Ok200<Vec<Bar>>> {
    let ctx = resolve(&state, &run_id).await?;
    let tf = q.tf.unwrap_or(Timeframe::M1);
    let all = released_bars(&state, &ctx, &ticker, tf).await?;
    Ok(ok(window(all, &q), ctx.meta()))
}

/// Indicator series aligned to the bars of the same request.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/symbols/{ticker}/indicators", tag = "market",
    params(("run_id" = String, Path, description = "Run id or `current`"), ("ticker" = String, Path, description = "Ticker"), BarsQuery),
    responses((status = 200, description = "Indicator series", body = Envelope<IndicatorSeriesBody>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn indicators(
    State(state): State<AppState>,
    Path((run_id, ticker)): Path<(String, String)>,
    Query(q): Query<BarsQuery>,
) -> ApiResult<Ok200<IndicatorSeriesBody>> {
    let ctx = resolve(&state, &run_id).await?;
    let tf = q.tf.unwrap_or(Timeframe::M1);
    let (set, with_rv_pace) = match q.set.as_deref() {
        Some(s) => {
            let names: Vec<&str> = s.split(',').map(str::trim).collect();
            let rest: Vec<&str> = names.iter().copied().filter(|n| *n != "rv_pace").collect();
            (IndicatorSet::parse(&rest.join(","))?, rest.len() < names.len())
        }
        None => (IndicatorSet::ALL, true),
    };
    let all = released_bars(&state, &ctx, &ticker, tf).await?;
    let mut series = IndicatorSeries::compute(&all, tf, set);
    if with_rv_pace {
        let values = rv_pace_series(&state, &ctx, &ticker, tf, &all).await?;
        series.series.push(siddhi_features::NamedSeries {
            name: "rv_pace",
            values,
        });
    }
    let keep = window(all, &q);
    let start = series
        .ts
        .partition_point(|t| keep.first().is_some_and(|b| *t < b.ts));
    let end = start + keep.len();
    let body = IndicatorSeriesBody {
        ts: series.ts.get(start..end).map_or_else(Vec::new, <[Ts]>::to_vec),
        series: series
            .series
            .into_iter()
            .map(|s| {
                (
                    s.name.to_owned(),
                    s.values
                        .get(start..end)
                        .map_or_else(Vec::new, <[Option<f64>]>::to_vec),
                )
            })
            .collect(),
    };
    Ok(ok(body, ctx.meta()))
}

/// `rv_pace` aligned to `bars` of `tf`: from the active run's recorded volatility context; all `null`
/// for a stored run (the context is not stored) and for `1d`.
async fn rv_pace_series(
    state: &AppState,
    ctx: &RunCtx,
    ticker: &str,
    tf: Timeframe,
    bars: &[Bar],
) -> ApiResult<Vec<Option<f64>>> {
    let Some(a) = &ctx.active else {
        return Ok(vec![None; bars.len()]);
    };
    if tf == Timeframe::D1 {
        return Ok(vec![None; bars.len()]);
    }
    let s = symbol_of(&a.universe, ticker)?;
    let minute = if tf == Timeframe::M1 {
        bars.to_vec()
    } else {
        released_bars(state, ctx, ticker, Timeframe::M1).await?
    };
    let values = a.with_bars(|c| crate::rvpace::rv_pace_1m(&minute, s.index(), c.vol()));
    Ok(if tf == Timeframe::M1 {
        values
    } else {
        crate::rvpace::align(bars, tf, &minute, &values)
    })
}

/// Current features of one symbol (active run only).
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/symbols/{ticker}/features", tag = "market",
    params(("run_id" = String, Path, description = "Run id or `current`"), ("ticker" = String, Path, description = "Ticker")),
    responses((status = 200, description = "Features", body = Envelope<FeatureSet>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn features(
    State(state): State<AppState>,
    Path((run_id, ticker)): Path<(String, String)>,
) -> ApiResult<Ok200<FeatureSet>> {
    let ctx = resolve(&state, &run_id).await?;
    let Some(snap) = ctx.snapshot() else {
        return Err(ApiError::not_found("features are kept for the active run only"));
    };
    let s = symbol_of(&snap.universe, &ticker)?;
    let f = snap
        .features_of(s)
        .cloned()
        .ok_or_else(|| ApiError::not_found("no features yet"))?;
    Ok(ok(f, ctx.meta()))
}

/// Catalyst items of one symbol published up to the clock.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/symbols/{ticker}/catalysts", tag = "market",
    params(("run_id" = String, Path, description = "Run id or `current`"), ("ticker" = String, Path, description = "Ticker")),
    responses((status = 200, description = "Catalysts", body = Envelope<Vec<CatalystItem>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn catalysts(
    State(state): State<AppState>,
    Path((run_id, ticker)): Path<(String, String)>,
) -> ApiResult<Ok200<Vec<CatalystItem>>> {
    let ctx = resolve(&state, &run_id).await?;
    let cut = cutoff(&ctx);
    let data = state.0.regen.get(&ctx.info.config, ctx.sessions_seen()).await?;
    let s = symbol_of(&data.universe, &ticker)?;
    let list = data
        .catalysts
        .iter()
        .filter(|c| c.symbol == s && c.ts <= cut)
        .cloned()
        .collect();
    Ok(ok(list, ctx.meta()))
}

/// Trading halts up to the clock; an end after the clock is not yet known and shows as `null`.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/halts", tag = "market",
    params(("run_id" = String, Path, description = "Run id or `current`"), HaltsQuery),
    responses((status = 200, description = "Halts", body = Envelope<Vec<Halt>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn halts(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(q): Query<HaltsQuery>,
) -> ApiResult<Ok200<Vec<Halt>>> {
    let ctx = resolve(&state, &run_id).await?;
    let cut = cutoff(&ctx);
    let data = state.0.regen.get(&ctx.info.config, ctx.sessions_seen()).await?;
    let list = data
        .halts
        .iter()
        .filter(|h| h.start <= cut)
        .map(|h| {
            let mut h = *h;
            if h.end.is_some_and(|e| e > cut) {
                h.end = None;
            }
            h
        })
        .filter(|h| !q.active.unwrap_or(false) || h.end.is_none())
        .collect();
    Ok(ok(list, ctx.meta()))
}
