//! Plans, decisions, orders, fills, ledger, positions and trades (docs/04 §6–8).

use artha_core::ids::{OrderId, PlanId, RunId};
use artha_core::ledger::{LedgerEntry, Position};
use artha_core::order::{Fill, Order};
use artha_core::plan::{Abstention, TradePlan};
use artha_core::risk::{AllocationDecision, RiskDecision};
use artha_core::trade::{PlanResolution, Trade};
use rusqlite::types::Value;
use serde::Serialize;

use super::filters::{
    AbstentionFilter, DecisionFilter, FillFilter, LedgerFilter, OrderFilter, PlanFilter, ShadowFilter,
    TradeFilter, day_bounds,
};
use super::{Reader, Where};
use crate::codec::{int, uint, wire_str};
use crate::error::StoreResult;
use crate::page::{Page, Paged};

/// The whole trail of one plan (`GET /runs/{id}/plans/{plan_id}`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlanTrail {
    /// The plan, with its current status.
    pub plan: TradePlan,
    /// The latest allocation decision.
    pub allocation: Option<AllocationDecision>,
    /// The latest risk decision about the plan.
    pub decision: Option<RiskDecision>,
    /// Orders of the plan, by id.
    pub orders: Vec<Order>,
    /// Fills of those orders, by id.
    pub fills: Vec<Fill>,
    /// The closed trade, if any (the first by id).
    pub trade: Option<Trade>,
    /// The shadow resolution, if resolved.
    pub resolution: Option<PlanResolution>,
}

/// An order with its fills (`GET /runs/{id}/orders/{order_id}`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OrderDetail {
    /// The order.
    pub order: Order,
    /// Its fills, by id.
    pub fills: Vec<Fill>,
}

/// Stored record counts of one strategy (`GET /runs/{id}/strategies`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StrategyCounts {
    /// Strategy id.
    pub id: String,
    /// Plans proposed.
    pub plans: u64,
    /// Abstentions.
    pub abstentions: u64,
    /// Closed trades.
    pub trades: u64,
}

/// Run-scoped arguments `[run, x]`.
fn args(run: &RunId, x: Value) -> [Value; 2] {
    [Value::Text(run.as_str().to_owned()), x]
}

impl Reader {
    /// Plans, newest first.
    pub fn plans(&self, run: &RunId, f: &PlanFilter, page: &Page) -> StoreResult<Paged<TradePlan>> {
        let mut w = Where::run(run);
        if let Some(s) = f.status {
            w.eq("status", Value::Text(wire_str(&s)?));
        }
        if let Some(s) = &f.strategy {
            w.eq("strategy", Value::Text(s.clone()));
        }
        if let Some(b) = f.bucket {
            w.eq("bucket", Value::Text(wire_str(&b)?));
        }
        if let Some(s) = f.symbol {
            w.eq("symbol_id", Value::Integer(s.0.into()));
        }
        if let Some(d) = f.day {
            let (lo, hi) = day_bounds(d);
            w.raw(
                "created_ms >= ? AND created_ms < ?",
                vec![Value::Integer(lo), Value::Integer(hi)],
            );
        }
        match f.shadow {
            ShadowFilter::Exclude => w.raw("json_extract(json, '$.shadow_reason') IS NULL", vec![]),
            ShadowFilter::Only => w.raw("json_extract(json, '$.shadow_reason') IS NOT NULL", vec![]),
            ShadowFilter::Include => {}
        }
        self.int_page("plans", "plans", "plan_id", w, page)
    }

    /// One plan; `None` if absent.
    pub fn plan(&self, run: &RunId, plan: PlanId) -> StoreResult<Option<TradePlan>> {
        self.json_opt(
            "SELECT json FROM plans WHERE run_id = ?1 AND plan_id = ?2",
            &args(run, Value::Integer(int(plan.0)?)),
        )
    }

    /// Every plan of a run, oldest first (for evaluation).
    pub fn plans_all(&self, run: &RunId) -> StoreResult<Vec<TradePlan>> {
        self.json_all(
            "SELECT json FROM plans WHERE run_id = ?1 ORDER BY plan_id",
            &[Value::Text(run.as_str().into())],
        )
    }

    /// The trail of one plan; `None` if the plan is absent.
    pub fn plan_trail(&self, run: &RunId, plan_id: PlanId) -> StoreResult<Option<PlanTrail>> {
        let Some(plan) = self.plan(run, plan_id)? else {
            return Ok(None);
        };
        let a = args(run, Value::Integer(int(plan_id.0)?));
        let allocation = self.json_opt(
            "SELECT json FROM allocations WHERE run_id = ?1 AND plan_id = ?2 ORDER BY ts_ms DESC LIMIT 1",
            &a,
        )?;
        let decision = self.json_opt(
            "SELECT json FROM decisions WHERE run_id = ?1 AND plan_id = ?2 ORDER BY decision_id DESC LIMIT 1",
            &a,
        )?;
        let orders = self.json_all(
            "SELECT json FROM orders WHERE run_id = ?1 AND plan_id = ?2 ORDER BY order_id",
            &a,
        )?;
        let fills = self.json_all(
            "SELECT f.json FROM fills f JOIN orders o ON o.run_id = f.run_id AND o.order_id = f.order_id
             WHERE f.run_id = ?1 AND o.plan_id = ?2 ORDER BY f.fill_id",
            &a,
        )?;
        let trade = self.json_opt(
            "SELECT json FROM trades WHERE run_id = ?1 AND json_extract(json, '$.plan') = ?2 ORDER BY trade_id LIMIT 1",
            &a,
        )?;
        let resolution = self.json_opt(
            "SELECT json FROM resolutions WHERE run_id = ?1 AND plan_id = ?2",
            &a,
        )?;
        Ok(Some(PlanTrail {
            plan,
            allocation,
            decision,
            orders,
            fills,
            trade,
            resolution,
        }))
    }

    /// Abstentions, newest first.
    pub fn abstentions(
        &self,
        run: &RunId,
        f: &AbstentionFilter,
        page: &Page,
    ) -> StoreResult<Paged<Abstention>> {
        let mut w = Where::run(run);
        if let Some(s) = &f.strategy {
            w.eq("strategy", Value::Text(s.clone()));
        }
        if let Some(c) = f.code {
            w.eq("code", Value::Text(wire_str(&c)?));
        }
        if let Some(d) = f.day {
            let (lo, hi) = day_bounds(d);
            w.raw(
                "ts_ms >= ? AND ts_ms < ?",
                vec![Value::Integer(lo), Value::Integer(hi)],
            );
        }
        self.int_page("abstentions", "abstentions", "seq", w, page)
    }

    /// Risk decisions, newest first; `code` selects decisions in which that check failed.
    pub fn decisions(
        &self,
        run: &RunId,
        f: &DecisionFilter,
        page: &Page,
    ) -> StoreResult<Paged<RiskDecision>> {
        let mut w = Where::run(run);
        if let Some(a) = f.approved {
            w.eq("approved", Value::Integer(a.into()));
        }
        if let Some(c) = f.code {
            w.raw(
                "EXISTS (SELECT 1 FROM json_each(decisions.json, '$.checks') WHERE json_extract(value, '$.code') = ?
                   AND json_extract(value, '$.passed') = 0)",
                vec![Value::Text(wire_str(&c)?)],
            );
        }
        self.int_page("decisions", "decisions", "decision_id", w, page)
    }

    /// Open positions, by symbol.
    pub fn positions(&self, run: &RunId) -> StoreResult<Vec<Position>> {
        self.json_all(
            "SELECT json FROM positions WHERE run_id = ?1 ORDER BY symbol_id",
            &[Value::Text(run.as_str().into())],
        )
    }

    /// Ledger entries, newest first.
    pub fn ledger(&self, run: &RunId, f: &LedgerFilter, page: &Page) -> StoreResult<Paged<LedgerEntry>> {
        let mut w = Where::run(run);
        if let Some(k) = f.kind {
            w.eq("kind", Value::Text(wire_str(&k)?));
        }
        self.int_page("ledger", "ledger", "seq", w, page)
    }

    /// Orders, newest first.
    pub fn orders(&self, run: &RunId, f: &OrderFilter, page: &Page) -> StoreResult<Paged<Order>> {
        let mut w = Where::run(run);
        if let Some(s) = f.status {
            w.eq("status", Value::Text(wire_str(&s)?));
        }
        if let Some(s) = f.symbol {
            w.eq("symbol_id", Value::Integer(s.0.into()));
        }
        self.int_page("orders", "orders", "order_id", w, page)
    }

    /// One order with its fills; `None` if absent.
    pub fn order(&self, run: &RunId, order: OrderId) -> StoreResult<Option<OrderDetail>> {
        let a = args(run, Value::Integer(int(order.0)?));
        let Some(o) = self.json_opt("SELECT json FROM orders WHERE run_id = ?1 AND order_id = ?2", &a)?
        else {
            return Ok(None);
        };
        let fills = self.json_all(
            "SELECT json FROM fills WHERE run_id = ?1 AND order_id = ?2 ORDER BY fill_id",
            &a,
        )?;
        Ok(Some(OrderDetail { order: o, fills }))
    }

    /// Fills, newest first.
    pub fn fills(&self, run: &RunId, page: &Page) -> StoreResult<Paged<Fill>> {
        self.fills_filtered(run, &FillFilter::default(), page)
    }

    /// Fills matching `f`, newest first.
    pub fn fills_filtered(&self, run: &RunId, f: &FillFilter, page: &Page) -> StoreResult<Paged<Fill>> {
        let mut w = Where::run(run);
        if let Some(s) = f.symbol {
            w.eq("symbol_id", Value::Integer(s.0.into()));
        }
        self.int_page("fills", "fills", "fill_id", w, page)
    }

    /// The latest allocation decision of each plan in `plans` (same order; `None` when unsized).
    pub fn latest_allocations(
        &self,
        run: &RunId,
        plans: &[PlanId],
    ) -> StoreResult<Vec<Option<AllocationDecision>>> {
        plans
            .iter()
            .map(|p| {
                self.json_opt(
                    "SELECT json FROM allocations WHERE run_id = ?1 AND plan_id = ?2 ORDER BY ts_ms DESC LIMIT 1",
                    &args(run, Value::Integer(int(p.0)?)),
                )
            })
            .collect()
    }

    /// Closed trades, newest first.
    pub fn trades(&self, run: &RunId, f: &TradeFilter, page: &Page) -> StoreResult<Paged<Trade>> {
        let mut w = Where::run(run);
        if let Some(s) = &f.strategy {
            w.eq("strategy", Value::Text(s.clone()));
        }
        if let Some(b) = f.bucket {
            w.eq("bucket", Value::Text(wire_str(&b)?));
        }
        if let Some(e) = f.exit_reason {
            w.raw(
                "json_extract(json, '$.exit_reason') = ?",
                vec![Value::Text(wire_str(&e)?)],
            );
        }
        if let Some(s) = f.symbol {
            w.eq("symbol_id", Value::Integer(s.0.into()));
        }
        self.int_page("trades", "trades", "trade_id", w, page)
    }

    /// Every closed trade of a run, oldest first (for evaluation).
    pub fn trades_all(&self, run: &RunId) -> StoreResult<Vec<Trade>> {
        self.json_all(
            "SELECT json FROM trades WHERE run_id = ?1 ORDER BY trade_id",
            &[Value::Text(run.as_str().into())],
        )
    }

    /// Every shadow resolution of a run, by plan (for calibration).
    pub fn resolutions_all(&self, run: &RunId) -> StoreResult<Vec<PlanResolution>> {
        self.json_all(
            "SELECT json FROM resolutions WHERE run_id = ?1 ORDER BY plan_id",
            &[Value::Text(run.as_str().into())],
        )
    }

    /// Plans, abstentions and trades per strategy id, ordered by id.
    pub fn strategy_counts(&self, run: &RunId) -> StoreResult<Vec<StrategyCounts>> {
        let mut st = self.conn.prepare_cached(
            "SELECT id, SUM(p), SUM(a), SUM(t) FROM (
               SELECT strategy AS id, 1 AS p, 0 AS a, 0 AS t FROM plans WHERE run_id = ?1
               UNION ALL SELECT strategy, 0, 1, 0 FROM abstentions WHERE run_id = ?1
               UNION ALL SELECT strategy, 0, 0, 1 FROM trades WHERE run_id = ?1 AND strategy IS NOT NULL
             ) GROUP BY id ORDER BY id",
        )?;
        let rows = st.query_map([run.as_str()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?;
        rows.map(|row| {
            let (id, p, a, t) = row?;
            Ok(StrategyCounts {
                id,
                plans: uint(p)?,
                abstentions: uint(a)?,
                trades: uint(t)?,
            })
        })
        .collect()
    }
}
