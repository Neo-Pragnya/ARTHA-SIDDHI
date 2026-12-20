//! One minute close of the paper broker: the fill loop of docs/10 §3.

use super::PaperBroker;
use crate::broker::{BrokerEvent, LiquidityLookup};
use crate::rules::{self, BarView, StopLimitResult};
use artha_core::cost::{ExecConfig, fill_fees, impact};
use artha_core::ids::{FillId, OrderId, SymbolId};
use artha_core::market::{Bar, Quote};
use artha_core::order::{Fill, OrderKind, OrderRole, OrderStatus, Tif};
use artha_core::time::Ts;
use std::collections::{BTreeMap, BTreeSet};

type Events = Vec<(OrderId, BrokerEvent)>;

/// The inputs of one minute close.
struct Minute<'a> {
    ts: Ts,
    bars: BTreeMap<SymbolId, Bar>,
    fresh: BTreeMap<SymbolId, Quote>,
    liq: &'a dyn LiquidityLookup,
    /// Shares still available per symbol in this bar (§3.6).
    caps: BTreeMap<SymbolId, i64>,
    /// OCO groups whose stop triggers in this bar: their targets do not fill (§3.5 rule 1).
    stopped: BTreeSet<u64>,
}

/// `floor(max_participation × v)`, shares; 0 for non-finite or negative input.
pub(crate) fn participation_cap(cfg: &ExecConfig, v: f64) -> i64 {
    let cap = (cfg.max_participation * v).floor();
    if cap.is_finite() && cap > 0.0 {
        cap as i64
    } else {
        0
    }
}

/// Half the spread of a usable quote, dollars.
pub(crate) fn half_spread(q: &Quote) -> Option<f64> {
    let ok = q.bid > 0.0 && q.ask >= q.bid && q.bid.is_finite() && q.ask.is_finite();
    ok.then(|| (q.ask - q.bid) / 2.0)
}

fn is_working(s: OrderStatus) -> bool {
    matches!(s, OrderStatus::New | OrderStatus::PartiallyFilled)
}

impl PaperBroker {
    /// Evaluates every working order against this minute's bars, then IOC remainders and plan
    /// expiries; finally remembers the quotes for the next minute's half-spread.
    pub(super) fn step(
        &mut self,
        ts: Ts,
        bars: &[(SymbolId, Bar)],
        quotes: &[(SymbolId, Quote)],
        liq: &dyn LiquidityLookup,
        ev: &mut Events,
    ) {
        self.halts.prune(ts);
        let mut m = Minute {
            ts,
            bars: bars
                .iter()
                .filter(|(_, b)| b.n > 0 && b.is_valid())
                .copied()
                .collect(),
            fresh: quotes
                .iter()
                .filter(|(_, q)| half_spread(q).is_some())
                .copied()
                .collect(),
            liq,
            caps: BTreeMap::new(),
            stopped: BTreeSet::new(),
        };
        m.stopped = self.stopped_groups(&m);
        for i in 0..self.live.len() {
            self.eval(i, &mut m, ev);
        }
        for i in 0..self.live.len() {
            let o = &self.live[i];
            if o.intent.tif == Tif::Ioc && is_working(o.status) && self.meta[i].active_since < ts {
                self.end_order(i, OrderStatus::Cancelled, "ioc remainder", ts, ev);
            }
        }
        for i in 0..self.live.len() {
            if !self.live[i].status.is_terminal() && self.meta[i].expiry.is_some_and(|e| e <= ts) {
                self.end_order(i, OrderStatus::Expired, "plan expiry", ts, ev);
            }
        }
        self.quotes.extend(m.fresh);
    }

    /// The bar of `symbol` if it can trade in this minute (present, valid, traded, not halted).
    fn tradable(&self, symbol: SymbolId, m: &Minute<'_>) -> Option<Bar> {
        let bar = m.bars.get(&symbol).copied()?;
        (!self.halts.is_halted(symbol, m.ts)).then_some(bar)
    }

    /// The view of a bar with the half-spread of the last quote known before it began
    /// (this minute's quote only when no earlier one exists).
    fn view(&self, symbol: SymbolId, bar: &Bar, m: &Minute<'_>) -> BarView {
        let q = self.quotes.get(&symbol).or_else(|| m.fresh.get(&symbol));
        BarView::new(bar, q.and_then(half_spread).unwrap_or(0.0))
    }

    fn stopped_groups(&self, m: &Minute<'_>) -> BTreeSet<u64> {
        let mut set = BTreeSet::new();
        for (o, meta) in self.live.iter().zip(&self.meta) {
            let (OrderKind::Stop { px }, Some(g)) = (o.intent.kind, o.intent.oco) else {
                continue;
            };
            if o.intent.role != OrderRole::StopLoss || !is_working(o.status) || meta.active_since >= m.ts {
                continue;
            }
            if let Some(bar) = self.tradable(o.intent.symbol, m)
                && (meta.triggered || rules::stop_triggered(px, &self.view(o.intent.symbol, &bar, m)))
            {
                set.insert(g);
            }
        }
        set
    }

    fn eval(&mut self, i: usize, m: &mut Minute<'_>, ev: &mut Events) {
        let order = &self.live[i];
        if !is_working(order.status) {
            return;
        }
        let same_bar = std::mem::take(&mut self.meta[i].same_bar_stop);
        if self.meta[i].active_since >= m.ts && !same_bar {
            return; // created or activated at this step (§3, §3.5 rule 3)
        }
        let (sym, side, kind, role, oco) = (
            order.intent.symbol,
            order.intent.side,
            order.intent.kind,
            order.intent.role,
            order.intent.oco,
        );
        let remaining = order.intent.qty - order.filled_qty;
        let Some(bar) = self.tradable(sym, m) else { return };
        if remaining <= 0 {
            return;
        }
        let view = self.view(sym, &bar, m);
        let cap = *m
            .caps
            .entry(sym)
            .or_insert_with(|| participation_cap(&self.cfg, bar.v));
        let qty = remaining.min(cap);
        let imp = if qty > 0 {
            let sigma = m.liq.sigma_day(sym).unwrap_or(0.0);
            let adv = m.liq.adv20(sym).unwrap_or(0.0);
            impact(bar.o, sigma, qty as f64, adv, &self.cfg)
        } else {
            0.0
        };
        let triggered = self.meta[i].triggered;
        let px = match kind {
            OrderKind::Market => Some(rules::market(side, &view, imp)),
            // The remainder of a triggered stop is a market sell at the following bars' prices (§3.6).
            OrderKind::Stop { .. } if triggered => Some(rules::market(side, &view, imp)),
            OrderKind::Stop { px: stop } => {
                let slip = rules::stop_slip(stop, &self.cfg);
                let px = if same_bar {
                    Some(rules::stop_sell_inside(stop, &view, imp, slip))
                } else {
                    rules::stop_sell(stop, &view, imp, slip)
                };
                if px.is_some() {
                    self.on_stop_trigger(i, m.ts, ev);
                }
                px
            }
            OrderKind::Limit { px: lim } => {
                let stopped = role == OrderRole::TakeProfit && oco.is_some_and(|g| m.stopped.contains(&g));
                if stopped {
                    None
                } else {
                    rules::limit(side, lim, &view, imp)
                }
            }
            OrderKind::StopLimit { limit: lim, .. } if triggered => rules::limit(side, lim, &view, imp),
            OrderKind::StopLimit { stop, limit } => match rules::stop_limit_buy(stop, limit, &view, imp) {
                StopLimitResult::NoFill => None,
                StopLimitResult::Fill(fill_px) => {
                    self.meta[i].triggered = true;
                    Some(fill_px)
                }
                StopLimitResult::Rest => {
                    self.meta[i].triggered = true;
                    None
                }
            },
        };
        if let Some(px) = px
            && qty > 0
        {
            // On the tick against the account, after spread and impact (docs/10 §3).
            let px = rules::to_tick(side, view.clamp(side, px));
            self.apply_fill(i, qty, px, &bar, m.ts, ev);
            if let Some(c) = m.caps.get_mut(&sym) {
                *c -= qty;
            }
        }
    }

    /// A stop has triggered: its OCO siblings are cancelled and a still-working parent entry stops buying.
    fn on_stop_trigger(&mut self, i: usize, ts: Ts, ev: &mut Events) {
        if std::mem::replace(&mut self.meta[i].triggered, true) {
            return;
        }
        let (id, oco) = (self.live[i].id, self.live[i].intent.oco);
        if let Some(g) = oco {
            for j in 0..self.live.len() {
                if j != i && self.live[j].intent.oco == Some(g) && self.meta[j].parent != Some(id) {
                    self.end_order(j, OrderStatus::Cancelled, "oco: stop triggered", ts, ev);
                }
            }
        }
        self.end_parent(i, ts, ev);
    }

    /// An exit of a bracket acted while its entry still works: the entry's remainder is cancelled.
    fn end_parent(&mut self, i: usize, ts: Ts, ev: &mut Events) {
        if let Some(p) = self.meta[i].parent.and_then(|p| self.live_idx(p)) {
            self.end_order(p, OrderStatus::Cancelled, "bracket exit", ts, ev);
        }
    }

    fn apply_fill(&mut self, i: usize, q: i64, px: f64, bar: &Bar, ts: Ts, ev: &mut Events) {
        let fill_id = FillId(self.next_fill);
        self.next_fill += 1;
        let o = &mut self.live[i];
        let side = o.intent.side;
        let ref_px = match (o.intent.kind, o.intent.role) {
            (OrderKind::Stop { px: s }, _) => s,
            (OrderKind::Limit { px: l }, OrderRole::TakeProfit) => l,
            (kind, _) => self.meta[i].ref_mid.unwrap_or(match kind {
                OrderKind::Limit { px: l } => l,
                OrderKind::StopLimit { stop, .. } => stop,
                _ => bar.o,
            }),
        };
        let slippage_bps = if ref_px > 0.0 {
            side.sign() as f64 * (px - ref_px) / ref_px * 1e4
        } else {
            0.0
        };
        let fill = Fill {
            id: fill_id,
            order: o.id,
            symbol: o.intent.symbol,
            side,
            qty: q,
            px,
            fees: fill_fees(side, px, q, &self.cfg),
            ts,
            ref_px,
            slippage_bps,
        };
        let filled = o.filled_qty + q;
        o.avg_px = (o.avg_px * o.filled_qty as f64 + px * q as f64) / filled as f64;
        o.filled_qty = filled;
        o.status = if filled >= o.intent.qty {
            OrderStatus::Filled
        } else {
            OrderStatus::PartiallyFilled
        };
        o.updated = ts;
        let (id, role, oco, sym) = (o.id, o.intent.role, o.intent.oco, o.intent.symbol);
        ev.push((id, BrokerEvent::Filled(fill)));
        ev.push((id, BrokerEvent::Updated(o.clone())));
        *self.positions.entry(sym).or_insert(0) += side.sign() * q;

        self.grow_children(id, role, filled, q, bar, ts, ev);
        if let Some(g) = oco
            && role != OrderRole::StopLoss
        {
            self.reduce_oco(i, g, q, ts, ev);
        }
        if role != OrderRole::Entry {
            self.end_parent(i, ts, ev);
        }
    }

    /// Children of a filled order become `New` for the filled quantity, then grow with each fill.
    #[allow(clippy::too_many_arguments)]
    fn grow_children(
        &mut self,
        id: OrderId,
        role: OrderRole,
        filled: i64,
        q: i64,
        bar: &Bar,
        ts: Ts,
        ev: &mut Events,
    ) {
        for j in 0..self.live.len() {
            if self.meta[j].parent != Some(id) || self.live[j].status.is_terminal() {
                continue;
            }
            let c = &mut self.live[j];
            if c.status == OrderStatus::Held {
                c.status = OrderStatus::New;
                c.intent.qty = filled;
                self.meta[j].active_since = ts;
            } else {
                c.intent.qty += q;
            }
            c.updated = ts;
            if let OrderKind::Stop { px: s } = c.intent.kind
                && role == OrderRole::Entry
                && c.intent.role == OrderRole::StopLoss
                && self.cfg.same_bar_stop
                && self.meta[j].active_since == ts
                && rules::stop_triggered(s, &BarView::new(bar, 0.0))
            {
                self.meta[j].same_bar_stop = true; // §3.5 rule 2
            }
            ev.push((c.id, BrokerEvent::Updated(c.clone())));
        }
    }

    /// A partial or full fill of one OCO member reduces the others by the same amount.
    fn reduce_oco(&mut self, i: usize, g: u64, q: i64, ts: Ts, ev: &mut Events) {
        let id = self.live[i].id;
        let parent = self.meta[i].parent;
        for j in 0..self.live.len() {
            let c = &self.live[j];
            let related = self.meta[j].parent == Some(id) || Some(c.id) == parent;
            if j == i
                || related
                || c.intent.oco != Some(g)
                || c.status.is_terminal()
                || c.status == OrderStatus::Held
            {
                continue;
            }
            let c = &mut self.live[j];
            c.intent.qty = (c.intent.qty - q).max(c.filled_qty);
            c.updated = ts;
            if c.intent.qty == c.filled_qty {
                self.end_order(j, OrderStatus::Cancelled, "oco", ts, ev);
            } else {
                ev.push((c.id, BrokerEvent::Updated(c.clone())));
            }
        }
    }
}
