//! Portfolio, orders and fills (docs/04 §7). Manual orders, cancels and closes are commands.

use super::screener::RangeQuery;
use super::{Ok200, ok, resolve, symbol_filter, symbol_of, universe};
use crate::dto::{ManualOrderBody, OrderDetailBody, PortfolioPoint};
use crate::envelope::{CommandAck, Envelope, PageQuery};
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::Json;
use crate::extract::{Path, Query};
use crate::items::{FillItem, ManualOrderAck, OrderItem, PositionItem};
use crate::state::AppState;
use artha_core::events::Command;
use artha_core::ids::OrderId;
use artha_core::ledger::{LedgerEntry, LedgerKind, PortfolioSnapshot, Position};
use artha_core::num::finite;
use artha_core::order::{OrderKind, OrderSide, OrderStatus};
use artha_store::{FillFilter, LedgerFilter, OrderFilter, PortfolioEvery};
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;

/// `?every=5m|session|day` of the portfolio history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, utoipa::ToSchema)]
pub enum Every {
    /// One point per five virtual minutes (the first snapshot of each 5-minute bucket) plus each
    /// session close.
    #[serde(rename = "5m")]
    FiveMinutes,
    /// One point per session close.
    #[serde(rename = "session")]
    Session,
    /// One point per session close (the daily equity series; same rows as `session`).
    #[serde(rename = "day")]
    Day,
}

/// `GET …/portfolio/history` parameters.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct HistoryQuery {
    /// Earliest time.
    pub from: Option<artha_core::time::Ts>,
    /// Latest time.
    pub to: Option<artha_core::time::Ts>,
    /// `5m` (default), `session` or `day`.
    pub every: Option<Every>,
}

/// `GET …/ledger` filters.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LedgerQuery {
    /// Entry kind.
    pub kind: Option<LedgerKind>,
}

/// `GET …/orders` filters.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct OrdersQuery {
    /// Status.
    pub status: Option<OrderStatus>,
    /// Ticker.
    pub symbol: Option<String>,
}

/// `GET …/fills` filters.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FillsQuery {
    /// Ticker.
    pub symbol: Option<String>,
}

/// The portfolio now.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/portfolio", tag = "portfolio",
    params(("run_id" = String, Path, description = "Run id or `current`")),
    responses((status = 200, description = "Portfolio", body = Envelope<PortfolioSnapshot>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn portfolio(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> ApiResult<Ok200<PortfolioSnapshot>> {
    let ctx = resolve(&state, &run_id).await?;
    let p = if let Some(s) = ctx.snapshot() {
        s.portfolio.clone()
    } else {
        let id = ctx.id().clone();
        state
            .0
            .readers
            .read(move |r| r.portfolio_latest(&id))
            .await?
            .ok_or_else(|| ApiError::not_found("no portfolio stored for this run"))?
    };
    Ok(ok(p, ctx.meta()))
}

/// Equity, cash, exposure and drawdown series, oldest first.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/portfolio/history", tag = "portfolio",
    params(("run_id" = String, Path, description = "Run id or `current`"), HistoryQuery),
    responses((status = 200, description = "Portfolio history", body = Envelope<Vec<PortfolioPoint>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn portfolio_history(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(q): Query<HistoryQuery>,
) -> ApiResult<Ok200<Vec<PortfolioPoint>>> {
    let ctx = resolve(&state, &run_id).await?;
    let range = RangeQuery {
        from: q.from,
        to: q.to,
    }
    .range();
    let every = match q.every {
        Some(Every::Session | Every::Day) => PortfolioEvery::Session,
        Some(Every::FiveMinutes) | None => PortfolioEvery::FiveMinutes,
    };
    let id = ctx.id().clone();
    let list = state
        .0
        .readers
        .read(move |r| r.portfolio_history(&id, range, every))
        .await?;
    let points = list
        .into_iter()
        .map(|p| PortfolioPoint {
            ts: p.as_of,
            equity: p.equity,
            cash: p.cash.settled + p.cash.unsettled,
            gross_exposure: p.gross_exposure,
            drawdown: finite(p.drawdown).unwrap_or(0.0),
        })
        .collect();
    Ok(ok(points, ctx.meta()))
}

/// Open positions.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/positions", tag = "portfolio",
    params(("run_id" = String, Path, description = "Run id or `current`")),
    responses((status = 200, description = "Positions with ticker", body = Envelope<Vec<PositionItem>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn positions(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> ApiResult<Ok200<Vec<PositionItem>>> {
    let ctx = resolve(&state, &run_id).await?;
    let u = universe(&state, &ctx).await?;
    let list: Vec<Position> = if let Some(s) = ctx.snapshot() {
        s.positions.clone()
    } else {
        let id = ctx.id().clone();
        state.0.readers.read(move |r| r.positions(&id)).await?
    };
    let items = list.into_iter().map(|p| PositionItem::new(&u, p)).collect();
    Ok(ok(items, ctx.meta()))
}

/// Exit a position at market through the gate (applied at the next step).
#[utoipa::path(post, path = "/api/v1/runs/{run_id}/positions/{ticker}/close", tag = "portfolio",
    params(("run_id" = String, Path, description = "Run id or `current`"), ("ticker" = String, Path, description = "Ticker")),
    responses((status = 202, description = "Accepted", body = Envelope<CommandAck>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn close_position(
    State(state): State<AppState>,
    Path((run_id, ticker)): Path<(String, String)>,
) -> ApiResult<(StatusCode, Ok200<CommandAck>)> {
    let ctx = resolve(&state, &run_id).await?;
    let run = ctx.live()?;
    let symbol = symbol_of(&run.universe, &ticker)?;
    if !run.snapshot().has_position(symbol) {
        return Err(ApiError::conflict(format!("no open position in {ticker}")));
    }
    ctx.command(Command::ClosePosition { symbol })
}

/// Ledger entries, newest first.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/ledger", tag = "portfolio",
    params(("run_id" = String, Path, description = "Run id or `current`"), LedgerQuery, PageQuery),
    responses((status = 200, description = "Ledger entries", body = Envelope<Vec<LedgerEntry>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn ledger(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(q): Query<LedgerQuery>,
    Query(p): Query<PageQuery>,
) -> ApiResult<Ok200<Vec<LedgerEntry>>> {
    let ctx = resolve(&state, &run_id).await?;
    let f = LedgerFilter { kind: q.kind };
    let (id, page) = (ctx.id().clone(), p.page());
    let res = state.0.readers.read(move |r| r.ledger(&id, &f, &page)).await?;
    Ok(ok(res.items, ctx.meta().cursor(res.next_cursor).total(res.total)))
}

/// Orders, newest first.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/orders", tag = "portfolio",
    params(("run_id" = String, Path, description = "Run id or `current`"), OrdersQuery, PageQuery),
    responses((status = 200, description = "Orders with ticker", body = Envelope<Vec<OrderItem>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn orders(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(q): Query<OrdersQuery>,
    Query(p): Query<PageQuery>,
) -> ApiResult<Ok200<Vec<OrderItem>>> {
    let ctx = resolve(&state, &run_id).await?;
    let u = universe(&state, &ctx).await?;
    let f = OrderFilter {
        status: q.status,
        symbol: symbol_filter(&u, q.symbol.as_deref())?,
    };
    let (id, page) = (ctx.id().clone(), p.page());
    let res = state.0.readers.read(move |r| r.orders(&id, &f, &page)).await?;
    let items = res.items.into_iter().map(|o| OrderItem::new(&u, o)).collect();
    Ok(ok(items, ctx.meta().cursor(res.next_cursor).total(res.total)))
}

/// One order with its fills.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/orders/{order_id}", tag = "portfolio",
    params(("run_id" = String, Path, description = "Run id or `current`"), ("order_id" = u64, Path, description = "Order id")),
    responses((status = 200, description = "Order", body = Envelope<OrderDetailBody>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn order(
    State(state): State<AppState>,
    Path((run_id, order_id)): Path<(String, u64)>,
) -> ApiResult<Ok200<OrderDetailBody>> {
    let ctx = resolve(&state, &run_id).await?;
    let u = universe(&state, &ctx).await?;
    let id = ctx.id().clone();
    let d = state
        .0
        .readers
        .read(move |r| r.order(&id, OrderId(order_id)))
        .await?
        .ok_or_else(|| ApiError::not_found(format!("order {order_id} not found")))?;
    Ok(ok(
        OrderDetailBody {
            order: OrderItem::new(&u, d.order),
            fills: d.fills.into_iter().map(|f| FillItem::new(&u, f)).collect(),
        },
        ctx.meta(),
    ))
}

/// A manual paper order; it goes through the gate and the decision arrives by event.
#[utoipa::path(post, path = "/api/v1/runs/{run_id}/orders", tag = "portfolio", request_body = ManualOrderBody,
    params(("run_id" = String, Path, description = "Run id or `current`")),
    responses((status = 202, description = "Accepted, with the order's client_ref", body = Envelope<ManualOrderAck>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn place_order(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Json(body): Json<ManualOrderBody>,
) -> ApiResult<(StatusCode, Ok200<ManualOrderAck>)> {
    let ctx = resolve(&state, &run_id).await?;
    let run = ctx.live()?;
    let symbol = symbol_of(&run.universe, &body.ticker)?;
    if body.qty <= 0 {
        return Err(ApiError::unprocessable("qty must be positive"));
    }
    let px_ok = |px: f64| px.is_finite() && px > 0.0;
    let kind_ok = match body.kind {
        OrderKind::Market => true,
        OrderKind::Limit { px } | OrderKind::Stop { px } => px_ok(px),
        OrderKind::StopLimit { stop, limit } => px_ok(stop) && px_ok(limit),
    };
    if !kind_ok || body.stop_px.is_some_and(|p| !px_ok(p)) {
        return Err(ApiError::unprocessable("prices must be positive and finite"));
    }
    let snap = run.snapshot();
    if body.side == OrderSide::Buy && snap.kill.is_engaged() {
        return Err(ApiError::refused("the kill switch is engaged: no new entries"));
    }
    let client_ref = run.next_client_ref();
    let (status, resp) = ctx.command(Command::ManualOrder {
        symbol,
        side: body.side,
        qty: body.qty,
        kind: body.kind,
        stop_px: body.stop_px,
        client_ref: Some(client_ref.clone()),
    })?;
    let ack = resp.0;
    let meta = ack.meta;
    Ok((
        status,
        ok(
            ManualOrderAck {
                accepted: ack.data.accepted,
                applies_after: ack.data.applies_after,
                client_ref,
            },
            meta,
        ),
    ))
}

/// Cancel a working order (applied at the next step).
#[utoipa::path(post, path = "/api/v1/runs/{run_id}/orders/{order_id}/cancel", tag = "portfolio",
    params(("run_id" = String, Path, description = "Run id or `current`"), ("order_id" = u64, Path, description = "Order id")),
    responses((status = 202, description = "Accepted", body = Envelope<CommandAck>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn cancel_order(
    State(state): State<AppState>,
    Path((run_id, order_id)): Path<(String, u64)>,
) -> ApiResult<(StatusCode, Ok200<CommandAck>)> {
    let ctx = resolve(&state, &run_id).await?;
    let run = ctx.live()?;
    if !run
        .snapshot()
        .working_orders
        .iter()
        .any(|o| o.id == OrderId(order_id))
    {
        return Err(ApiError::conflict(format!("order {order_id} is not working")));
    }
    ctx.command(Command::CancelOrder {
        order: OrderId(order_id),
    })
}

/// Fills, newest first.
#[utoipa::path(get, path = "/api/v1/runs/{run_id}/fills", tag = "portfolio",
    params(("run_id" = String, Path, description = "Run id or `current`"), FillsQuery, PageQuery),
    responses((status = 200, description = "Fills with ticker", body = Envelope<Vec<FillItem>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn fills(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(q): Query<FillsQuery>,
    Query(p): Query<PageQuery>,
) -> ApiResult<Ok200<Vec<FillItem>>> {
    let ctx = resolve(&state, &run_id).await?;
    let u = universe(&state, &ctx).await?;
    let f = FillFilter {
        symbol: symbol_filter(&u, q.symbol.as_deref())?,
    };
    let (id, page) = (ctx.id().clone(), p.page());
    let res = state
        .0
        .readers
        .read(move |r| r.fills_filtered(&id, &f, &page))
        .await?;
    let items = res.items.into_iter().map(|x| FillItem::new(&u, x)).collect();
    Ok(ok(items, ctx.meta().cursor(res.next_cursor).total(res.total)))
}
