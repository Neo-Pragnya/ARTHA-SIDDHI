//! Stage 2 — ledger and positions: every fill is booked on the portfolio; order updates close
//! entries that ended unfilled and move plans through their life cycle (docs/03 §6–7).

use crate::kernel::Kernel;
use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::PlanId;
use artha_core::ledger::Position;
use artha_core::money::Money;
use artha_core::order::{Fill, Order, OrderRole, OrderSide, OrderStatus};
use artha_core::plan::PlanStatus;
use artha_core::time::Ts;
use artha_exec::BrokerEvent;

impl Kernel {
    /// Applies broker events in the order the broker reported them.
    pub(crate) fn apply_broker_events(&mut self, ts: Ts, evs: Vec<BrokerEvent>, out: &mut Vec<OutputEvent>) {
        for ev in evs {
            match ev {
                BrokerEvent::Filled(fill) => self.book_fill(ts, &fill, out),
                BrokerEvent::Updated(order) => self.order_updated(ts, order, out),
            }
        }
    }

    /// Emits the ledger entries recorded since the last drain.
    pub(crate) fn emit_ledger(&mut self, ts: Ts, out: &mut Vec<OutputEvent>) {
        for e in self.book.portfolio.drain_entries() {
            self.emit.push(out, ts, OutputBody::Ledger(e));
        }
    }

    /// Emits a plan status change and records it on the plan (terminal plans are forgotten).
    pub(crate) fn set_plan_status(
        &mut self,
        ts: Ts,
        plan: PlanId,
        status: PlanStatus,
        reason: Option<String>,
        out: &mut Vec<OutputEvent>,
    ) {
        let terminal = matches!(
            status,
            PlanStatus::Rejected | PlanStatus::Closed | PlanStatus::Expired | PlanStatus::Cancelled
        );
        if let Some(rec) = self.book.plans.get_mut(&plan) {
            if rec.plan.status == status {
                return;
            }
            rec.plan.status = status;
        } else {
            return;
        }
        if terminal {
            self.book.plans.remove(&plan);
        }
        self.emit
            .push(out, ts, OutputBody::PlanStatusChanged { plan, status, reason });
    }

    fn book_fill(&mut self, ts: Ts, fill: &Fill, out: &mut Vec<OutputEvent>) {
        self.emit.push(out, ts, OutputBody::Filled(fill.clone()));
        let Some(rec) = self.book.orders.get(&fill.order).cloned() else {
            self.report_invariant(
                ts,
                &format!("fill {} of an unknown order {}", fill.id.0, fill.order.0),
                out,
            );
            return;
        };
        let intent = rec.intent;
        let qty = fill.qty;
        let cost = ((fill.px - fill.ref_px).abs() * qty as f64).max(0.0);
        self.eval.counts.spread_impact_cost += Money::from_dollars(cost);
        if fill.side == OrderSide::Buy {
            self.eval.counts.buy_notional += Money::notional(fill.px, qty);
        }
        let before: Option<Position> = self.book.portfolio.positions().get(fill.symbol).cloned();
        let next_day = self.clock.next_day().unwrap_or_else(|| {
            let cal = UsEquityCalendar;
            cal.next_trading_day(cal.trading_day_of(ts))
        });
        match self
            .book
            .portfolio
            .apply_fill(fill, &intent, next_day, rec.exit_reason)
        {
            Ok(trade) => {
                self.emit_ledger(ts, out);
                let after = self.book.portfolio.positions().get(fill.symbol).cloned();
                let pos = match (after, before, &trade) {
                    (Some(p), _, _) => Some(p),
                    (None, Some(b), Some(t)) => Some(Position {
                        qty: 0,
                        last_px: fill.px,
                        unrealized: Money::ZERO,
                        realized: t.net,
                        ..b
                    }),
                    _ => None,
                };
                if let Some(p) = pos {
                    self.emit.push(out, ts, OutputBody::PositionUpdated(p));
                }
                if intent.role == OrderRole::Entry {
                    self.eval.counts.entry_qty_filled += qty;
                    if let Some(pid) = intent.plan
                        && let Some(r) = self.book.plans.get_mut(&pid)
                        && !r.entered
                    {
                        r.entered = true;
                        self.eval.counts.plans_entered += 1;
                        self.set_plan_status(ts, pid, PlanStatus::Open, None, out);
                    }
                }
                if let Some(t) = trade {
                    self.trade_closed(ts, t, out);
                }
            }
            Err(e) => self.report_invariant(ts, &format!("fill {} refused by the book: {e}", fill.id.0), out),
        }
        self.pf_dirty = true;
    }

    fn order_updated(&mut self, ts: Ts, order: Order, out: &mut Vec<OutputEvent>) {
        let terminal = order.status.is_terminal();
        let (role, plan, intent_id, symbol) = (
            order.intent.role,
            order.intent.plan,
            order.intent.id,
            order.intent.symbol,
        );
        let (status, filled, qty, reason) = (
            order.status,
            order.filled_qty,
            order.intent.qty,
            order.reason.clone(),
        );
        let id = order.id;
        self.emit.push(out, ts, OutputBody::OrderUpdated(order));
        if !terminal {
            return;
        }
        match role {
            OrderRole::Entry => {
                if filled < qty {
                    self.book.portfolio.close_entry(intent_id, ts);
                    self.emit_ledger(ts, out);
                    self.pf_dirty = true;
                }
                if filled == 0
                    && let Some(pid) = plan
                {
                    let st = match status {
                        OrderStatus::Expired => PlanStatus::Expired,
                        _ => PlanStatus::Cancelled,
                    };
                    self.set_plan_status(ts, pid, st, reason, out);
                }
            }
            OrderRole::Exit => {
                if self.book.exits.get(&symbol) == Some(&id) {
                    self.book.exits.remove(&symbol);
                }
            }
            OrderRole::StopLoss | OrderRole::TakeProfit => {}
        }
    }
}
