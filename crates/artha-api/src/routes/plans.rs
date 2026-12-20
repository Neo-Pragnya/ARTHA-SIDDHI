//! Plans, allocation and risk endpoints (docs/04 §6).

use super::{Ok200, ok, resolve, symbol_filter, universe};
use crate::dto::{KillSwitchBody, PlanTrailBody, StrategyCountsBody, StrategyInfo, StrategyToggleBody};
use crate::envelope::{CommandAck, Envelope, PageQuery};
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::Json;
use crate::extract::{Path, Query};
use crate::items::PlanItem;
use crate::state::AppState;
use artha_core::config::Policy;
use artha_core::events::Command;
use artha_core::ids::PlanId;
use artha_core::plan::{AbstainCode, Abstention, PlanStatus};
use artha_core::risk::{RiskCode, RiskDecision};
use artha_core::time::{BucketId, TradingDay};
use artha_store::{AbstentionFilter, DecisionFilter, PlanFilter, ShadowFilter};
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;

/// Which plans `GET …/plans` lists by `shadow_reason`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShadowQuery {
    /// Shadow plans only (`shadow_reason` set; status `shadow` or `superseded`).
    Only,
    /// Real plans only (the default).
    #[default]
    Exclude,
    /// Real and shadow plans.
    Include,
}

/// `GET …/plans` filters.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PlansQuery {
    /// Status.
    pub status: Option<PlanStatus>,
    /// Real plans, shadow plans or both: `only`, `exclude` (default) or `include`.
    pub shadow: Option<ShadowQuery>,
    /// Strategy id.
    pub strategy: Option<String>,
    /// Bucket.
    pub bucket: Option<BucketId>,
    /// Ticker.
    pub symbol: Option<String>,
    /// Plans created on this day (`YYYY-MM-DD`, America/New_York calendar day).
    pub day: Option<TradingDay>,
}

/// `GET …/abstentions` filters.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AbstentionsQuery {
    /// Strategy id.
    pub strategy: Option<String>,
    /// Abstention code.
    pub code: Option<AbstainCode>,
    /// Abstentions on this day (`YYYY-MM-DD`, America/New_York calendar day).
    pub day: Option<TradingDay>,
}

/// `GET …/decisions` filters.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DecisionsQuery {
    /// Approved or rejected.
    pub approved: Option<bool>,
    /// Decisions in which this check failed.
    pub code: Option<RiskCode>,
}

/// Plans, newest first.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/plans", tag = "plans",
    params(("run_id" = String, Path, description = "Run id or `current`"), PlansQuery, PageQuery),
    responses((status = 200, description = "Plans with ticker and latest allocation", body = Envelope<Vec<PlanItem>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn plans(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(q): Query<PlansQuery>,
    Query(p): Query<PageQuery>,
) -> ApiResult<Ok200<Vec<PlanItem>>> {
    let ctx = resolve(&state, &run_id).await?;
    let u = universe(&state, &ctx).await?;
    let f = PlanFilter {
        status: q.status,
        shadow: match q.shadow.unwrap_or_default() {
            ShadowQuery::Only => ShadowFilter::Only,
            ShadowQuery::Exclude => ShadowFilter::Exclude,
            ShadowQuery::Include => ShadowFilter::Include,
        },
        strategy: q.strategy,
        bucket: q.bucket,
        symbol: symbol_filter(&u, q.symbol.as_deref())?,
        day: q.day,
    };
    let (id, page) = (ctx.id().clone(), p.page());
    let (res, allocs) = state
        .0
        .readers
        .read(move |r| {
            let res = r.plans(&id, &f, &page)?;
            let ids: Vec<PlanId> = res.items.iter().map(|p| p.id).collect();
            let allocs = r.latest_allocations(&id, &ids)?;
            Ok((res, allocs))
        })
        .await?;
    let (next, total) = (res.next_cursor, res.total);
    let items = res
        .items
        .into_iter()
        .zip(allocs)
        .map(|(plan, a)| PlanItem::new(&u, plan, a.as_ref()))
        .collect();
    Ok(ok(items, ctx.meta().cursor(next).total(total)))
}

/// The whole trail of one plan.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/plans/{plan_id}", tag = "plans",
    params(("run_id" = String, Path, description = "Run id or `current`"), ("plan_id" = u64, Path, description = "Plan id")),
    responses((status = 200, description = "Plan trail", body = Envelope<PlanTrailBody>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn plan(
    State(state): State<AppState>,
    Path((run_id, plan_id)): Path<(String, u64)>,
) -> ApiResult<Ok200<PlanTrailBody>> {
    let ctx = resolve(&state, &run_id).await?;
    let u = universe(&state, &ctx).await?;
    let id = ctx.id().clone();
    let trail = state
        .0
        .readers
        .read(move |r| r.plan_trail(&id, PlanId(plan_id)))
        .await?
        .ok_or_else(|| ApiError::not_found(format!("plan {plan_id} not found")))?;
    Ok(ok(PlanTrailBody::new(&u, trail), ctx.meta()))
}

/// Abstentions, newest first.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/abstentions", tag = "plans",
    params(("run_id" = String, Path, description = "Run id or `current`"), AbstentionsQuery, PageQuery),
    responses((status = 200, description = "Abstentions", body = Envelope<Vec<Abstention>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn abstentions(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(q): Query<AbstentionsQuery>,
    Query(p): Query<PageQuery>,
) -> ApiResult<Ok200<Vec<Abstention>>> {
    let ctx = resolve(&state, &run_id).await?;
    let f = AbstentionFilter {
        strategy: q.strategy,
        code: q.code,
        day: q.day,
    };
    let (id, page) = (ctx.id().clone(), p.page());
    let res = state
        .0
        .readers
        .read(move |r| r.abstentions(&id, &f, &page))
        .await?;
    Ok(ok(res.items, ctx.meta().cursor(res.next_cursor).total(res.total)))
}

/// Risk decisions, newest first.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/decisions", tag = "plans",
    params(("run_id" = String, Path, description = "Run id or `current`"), DecisionsQuery, PageQuery),
    responses((status = 200, description = "Risk decisions", body = Envelope<Vec<RiskDecision>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn decisions(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(q): Query<DecisionsQuery>,
    Query(p): Query<PageQuery>,
) -> ApiResult<Ok200<Vec<RiskDecision>>> {
    let ctx = resolve(&state, &run_id).await?;
    let f = DecisionFilter {
        approved: q.approved,
        code: q.code,
    };
    let (id, page) = (ctx.id().clone(), p.page());
    let res = state.0.readers.read(move |r| r.decisions(&id, &f, &page)).await?;
    Ok(ok(res.items, ctx.meta().cursor(res.next_cursor).total(res.total)))
}

/// The run's policy.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/policy", tag = "plans",
    params(("run_id" = String, Path, description = "Run id or `current`")),
    responses((status = 200, description = "Policy", body = Envelope<Policy>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn policy(State(state): State<AppState>, Path(run_id): Path<String>) -> ApiResult<Ok200<Policy>> {
    let ctx = resolve(&state, &run_id).await?;
    let meta = ctx.meta();
    Ok(ok(ctx.info.config.policy, meta))
}

/// Engage or re-arm the kill switch (applied at the next step).
#[utoipa::path(post, path = "/api/v1/runs/{run_id}/kill-switch", tag = "plans", request_body = KillSwitchBody,
    params(("run_id" = String, Path, description = "Run id or `current`")),
    responses((status = 202, description = "Accepted", body = Envelope<CommandAck>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn kill_switch(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Json(body): Json<KillSwitchBody>,
) -> ApiResult<(StatusCode, Ok200<CommandAck>)> {
    let ctx = resolve(&state, &run_id).await?;
    let reason = if body.reason.trim().is_empty() {
        "console".to_owned()
    } else {
        body.reason
    };
    ctx.command(Command::KillSwitch {
        engage: body.engage,
        reason,
    })
}

/// The strategy registry with stored counts.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/strategies", tag = "plans",
    params(("run_id" = String, Path, description = "Run id or `current`")),
    responses((status = 200, description = "Strategies", body = Envelope<Vec<StrategyInfo>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn strategies(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> ApiResult<Ok200<Vec<StrategyInfo>>> {
    let ctx = resolve(&state, &run_id).await?;
    let id = ctx.id().clone();
    let counts = state.0.readers.read(move |r| r.strategy_counts(&id)).await?;
    let registry = artha_strategy::Registry::from_config(&ctx.info.config.strategies)?;
    let enabled = ctx.snapshot().map(|s| s.strategies_enabled.clone());
    let list = ctx
        .info
        .config
        .strategies
        .strategies
        .iter()
        .map(|s| {
            let c = counts.iter().find(|c| c.id == s.id);
            StrategyInfo {
                id: s.id.clone(),
                version: registry.get(&s.id).map_or(0, artha_strategy::Strategy::version),
                enabled: enabled
                    .as_ref()
                    .and_then(|e| e.get(&s.id).copied())
                    .unwrap_or(s.enabled),
                parameters: s.params.clone(),
                counts: StrategyCountsBody {
                    plans: c.map_or(0, |c| c.plans),
                    abstentions: c.map_or(0, |c| c.abstentions),
                    trades: c.map_or(0, |c| c.trades),
                },
            }
        })
        .collect();
    Ok(ok(list, ctx.meta()))
}

/// Enable or disable a strategy (applied at the next step).
#[utoipa::path(post, path = "/api/v1/runs/{run_id}/strategies/{strategy_id}", tag = "plans", request_body = StrategyToggleBody,
    params(("run_id" = String, Path, description = "Run id or `current`"), ("strategy_id" = String, Path, description = "Strategy id")),
    responses((status = 202, description = "Accepted", body = Envelope<CommandAck>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn set_strategy(
    State(state): State<AppState>,
    Path((run_id, strategy_id)): Path<(String, String)>,
    Json(body): Json<StrategyToggleBody>,
) -> ApiResult<(StatusCode, Ok200<CommandAck>)> {
    let ctx = resolve(&state, &run_id).await?;
    if !ctx
        .info
        .config
        .strategies
        .strategies
        .iter()
        .any(|s| s.id == strategy_id)
    {
        return Err(ApiError::not_found(format!("unknown strategy {strategy_id}")));
    }
    ctx.command(Command::SetStrategyEnabled {
        id: strategy_id,
        enabled: body.enabled,
    })
}
