//! `Portfolio`: ledger, positions, buckets and working entries kept consistent, plus the view
//! and the snapshot (docs/09 §2–3).

use crate::arith::{ceil_micros, px_micros};
use crate::buckets::Buckets;
use crate::error::PortfolioError;
use crate::ledger::Ledger;
use crate::positions::{EntryMeta, FillResult, Positions, position_risk};
use crate::view::{PortfolioView, WorkingEntry};
use artha_core::config::Policy;
use artha_core::ids::{IntentId, SymbolId};
use artha_core::ledger::{KillState, LedgerEntry, PortfolioSnapshot, SettlementDue};
use artha_core::money::Money;
use artha_core::order::{Fill, OrderIntent, OrderRole, OrderSide};
use artha_core::time::{TradingDay, Ts};
use artha_core::trade::{ExitReason, Trade};

/// The whole simulated book of one run. Every mutation keeps the derived numbers (equity, peak,
/// bucket reservations and open risk) current, so [`Portfolio::view`] is a borrow.
#[derive(Debug, Clone)]
pub struct Portfolio {
    ledger: Ledger,
    positions: Positions,
    buckets: Buckets,
    working: Vec<WorkingEntry>,
    equity: Money,
    equity_at_open: Money,
    peak_equity: Money,
    realized_day: Money,
}

impl Portfolio {
    /// Opens the account with `starting_cash` at `ts`; bucket envelopes are set from it.
    pub fn open(starting_cash: Money, ts: Ts, policy: &Policy) -> Self {
        let mut p = Self {
            ledger: Ledger::open(starting_cash, ts),
            positions: Positions::new(),
            buckets: Buckets::open_session(policy, starting_cash),
            working: Vec::new(),
            equity: starting_cash,
            equity_at_open: starting_cash,
            peak_equity: starting_cash,
            realized_day: Money::ZERO,
        };
        p.refresh();
        p
    }

    /// Session open: settles proceeds due by `today`, fixes `equity_at_open` and the envelopes,
    /// and resets the day's realised result. Positions carried in keep their bucket and count as used.
    pub fn start_session(&mut self, today: TradingDay, ts: Ts, policy: &Policy) {
        self.ledger.settle(today, ts);
        self.refresh();
        self.equity_at_open = self.equity;
        self.buckets = Buckets::open_session(policy, self.equity_at_open);
        for p in self.positions.all() {
            self.buckets.add_used(p.bucket, p.cost);
        }
        self.realized_day = Money::ZERO;
        self.refresh();
    }

    /// Accepts an approved entry: reserves `reserve` (see [`crate::reservation_amount`]) and records
    /// the working order with `meta`. Refused, unchanged, when the ledger refuses the reservation or
    /// the intent is not a buy with positive quantity.
    pub fn accept_entry(
        &mut self,
        intent: &OrderIntent,
        meta: EntryMeta,
        reserve: Money,
        ts: Ts,
    ) -> Result<(), PortfolioError> {
        if intent.side != OrderSide::Buy || intent.qty <= 0 {
            return Err(PortfolioError::InvalidEntry(intent.id));
        }
        if self.working.iter().any(|w| w.intent == intent.id) {
            return Err(crate::error::LedgerError::DuplicateReservation(intent.id).into());
        }
        self.ledger.reserve(intent.id, reserve, ts)?;
        let risk_per_share = if let Some(r) = meta.r_per_share {
            ceil_micros(r + meta.est_cost_per_share).unwrap_or(0)
        } else {
            // A manual entry: reserved price per share less the stop (all of it without a stop).
            let per_share = reserve.micros() / intent.qty;
            let stop = meta.stop_px.and_then(px_micros).unwrap_or(0);
            (per_share - stop).max(0)
        };
        let entry = WorkingEntry {
            intent: intent.id,
            symbol: intent.symbol,
            bucket: meta.bucket,
            qty: intent.qty,
            filled: 0,
            reserved: reserve,
            risk_per_share,
            meta,
        };
        let i = self.working.partition_point(|w| w.intent < intent.id);
        self.working.insert(i, entry);
        self.refresh();
        Ok(())
    }

    /// Books a fill on ledger, positions and buckets. Buys must belong to an accepted entry. For a
    /// sell, `exit_reason` (or, when `None`, the role: StopLoss → Stop, TakeProfit → Target, else
    /// Manual) is reported on the `Trade` if the position closes. Refused, unchanged, on an invalid
    /// fill or an oversell.
    pub fn apply_fill(
        &mut self,
        fill: &Fill,
        intent: &OrderIntent,
        next_day: TradingDay,
        exit_reason: Option<ExitReason>,
    ) -> Result<Option<Trade>, PortfolioError> {
        self.positions.validate(fill)?;
        let result = match fill.side {
            OrderSide::Buy => {
                let i = self
                    .working
                    .iter()
                    .position(|w| w.intent == intent.id)
                    .ok_or(PortfolioError::UnknownEntry(intent.id))?;
                let meta = self.working[i].meta.clone();
                let r = self.positions.apply_fill(fill, &meta, ExitReason::Manual)?;
                self.ledger.apply_fill(fill, intent, next_day);
                self.buckets
                    .add_used(meta.bucket, Money::notional(fill.px, fill.qty));
                let w = &mut self.working[i];
                w.filled += fill.qty;
                if w.filled >= w.qty {
                    self.working.remove(i);
                }
                r
            }
            OrderSide::Sell => {
                let reason = exit_reason.unwrap_or(match intent.role {
                    OrderRole::StopLoss => ExitReason::Stop,
                    OrderRole::TakeProfit => ExitReason::Target,
                    OrderRole::Entry | OrderRole::Exit => ExitReason::Manual,
                });
                let meta = self.positions.meta(fill.symbol).cloned();
                let Some(meta) = meta else {
                    return Err(PortfolioError::Oversell {
                        symbol: fill.symbol,
                        qty: fill.qty,
                        held: 0,
                    });
                };
                let r: FillResult = self.positions.apply_fill(fill, &meta, reason)?;
                self.ledger.apply_fill(fill, intent, next_day);
                r
            }
        };
        self.realized_day += result.realized;
        if let Some(t) = &result.trade {
            self.buckets.add_realized(t.bucket, t.net);
        }
        self.refresh();
        Ok(result.trade)
    }

    /// An entry order ended without filling completely (cancelled, expired, rejected): releases what
    /// remains of its reservation and forgets the working entry.
    pub fn close_entry(&mut self, intent: IntentId, ts: Ts) {
        self.ledger.release(intent, ts);
        self.working.retain(|w| w.intent != intent);
        self.refresh();
    }

    /// Marks `symbol` at `px` (last price, excursions, equity, peak).
    pub fn mark(&mut self, symbol: SymbolId, px: f64) {
        self.positions.mark(symbol, px);
        self.refresh();
    }

    /// Marks several symbols, then refreshes once.
    pub fn mark_all(&mut self, prices: &[(SymbolId, f64)]) {
        for &(s, px) in prices {
            self.positions.mark(s, px);
        }
        self.refresh();
    }

    /// Sets (or clears) the stop of the position in `symbol`.
    pub fn set_stop(&mut self, symbol: SymbolId, stop_px: Option<f64>) {
        self.positions.set_stop(symbol, stop_px);
        self.refresh();
    }

    fn refresh(&mut self) {
        let c = self.ledger.cash();
        self.equity = c.settled + c.unsettled + self.positions.market_value();
        self.peak_equity = self.peak_equity.max(self.equity);
        for w in &mut self.working {
            w.reserved = self.ledger.reserved_for(w.intent);
        }
        let (working, positions) = (&self.working, self.positions.all());
        self.buckets.set_derived(|id| {
            let reserved = working
                .iter()
                .filter(|w| w.bucket == id)
                .map(|w| w.reserved)
                .sum();
            let risk = positions
                .iter()
                .filter(|p| p.bucket == id)
                .map(position_risk)
                .sum();
            (reserved, risk)
        });
    }

    /// The borrowed read model for the allocator and the gate.
    pub fn view(&self, as_of: Ts) -> PortfolioView<'_> {
        PortfolioView {
            as_of,
            cash: self.ledger.cash(),
            equity: self.equity,
            equity_at_open: self.equity_at_open,
            peak_equity: self.peak_equity,
            positions: self.positions.all(),
            working: &self.working,
            buckets: self.buckets.states(),
        }
    }

    /// The portfolio snapshot at `as_of`, with the kill switch state held by the gate.
    pub fn snapshot(&self, as_of: Ts, kill: &KillState) -> PortfolioSnapshot {
        let v = self.view(as_of);
        PortfolioSnapshot {
            as_of,
            cash: v.cash,
            equity: v.equity,
            gross_exposure: self.positions.market_value(),
            day_pnl: v.day_pnl(),
            realized_day: self.realized_day,
            unrealized: self.positions.all().iter().map(|p| p.unrealized).sum(),
            peak_equity: v.peak_equity,
            drawdown: v.drawdown(),
            open_positions: self.positions.all().len() as u32,
            open_risk: v.open_risk(),
            buckets: self.buckets.states().to_vec(),
            kill: kill.clone(),
            pending_settlements: self.pending_settlements(),
        }
    }

    /// Unsettled proceeds summed by settlement day, ascending (`PortfolioSnapshot.pending_settlements`).
    pub fn pending_settlements(&self) -> Vec<SettlementDue> {
        let mut by_day: std::collections::BTreeMap<TradingDay, Money> = std::collections::BTreeMap::new();
        for p in self.ledger.pending() {
            *by_day.entry(p.settles_on).or_insert(Money::ZERO) += p.amount;
        }
        by_day
            .into_iter()
            .map(|(settle_day, amount)| SettlementDue { settle_day, amount })
            .collect()
    }

    /// Ledger entries recorded since the previous drain.
    pub fn drain_entries(&mut self) -> Vec<LedgerEntry> {
        self.ledger.drain_entries()
    }

    /// The ledger.
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    /// The positions.
    pub fn positions(&self) -> &Positions {
        &self.positions
    }

    /// The buckets.
    pub fn buckets(&self) -> &Buckets {
        &self.buckets
    }

    /// Working entry orders, sorted by intent.
    pub fn working(&self) -> &[WorkingEntry] {
        &self.working
    }

    /// Current equity (micro-dollars).
    pub fn equity(&self) -> Money {
        self.equity
    }

    /// Checks invariants 1–4 and 8 of docs/13 §2 (cash, buckets, equity, replay, no negative
    /// position) and the agreement of working entries with the ledger.
    pub fn check_invariants(&self) -> Result<(), String> {
        self.ledger.check_invariants()?;
        let c = self.ledger.cash();
        let equity = c.settled + c.unsettled + self.positions.market_value();
        if equity != self.equity {
            return Err(format!("equity {} differs from recomputed {equity}", self.equity));
        }
        let mut total = Money::ZERO;
        for b in self.buckets.states() {
            if b.used + b.reserved > b.envelope {
                return Err(format!(
                    "bucket {:?}: used {} + reserved {} exceeds envelope {}",
                    b.id, b.used, b.reserved, b.envelope
                ));
            }
            total += b.used + b.reserved;
        }
        if total > self.equity {
            return Err(format!("buckets use {total}, more than equity {}", self.equity));
        }
        if let Some(p) = self.positions.all().iter().find(|p| p.qty <= 0) {
            return Err(format!("position {:?} has quantity {}", p.symbol, p.qty));
        }
        let reserved: Money = self.working.iter().map(|w| w.reserved).sum();
        if reserved != c.reserved {
            return Err(format!(
                "working entries reserve {reserved}, ledger {}",
                c.reserved
            ));
        }
        Ok(())
    }
}
