//! Applying a batch of output events in one transaction, routing each body to its table.

use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::RunId;
use artha_core::ledger::PortfolioSnapshot;
use artha_core::risk::RiskSubject;
use artha_core::time::MINUTE_MS;
use rusqlite::{OptionalExtension, Transaction, params};

use super::{Retention, RunState, Writer};
use crate::codec::{int, to_json, wire_str};
use crate::error::{StoreError, StoreResult};

/// Width of a portfolio thinning bucket: 5 virtual minutes.
const PORTFOLIO_EVERY_MS: i64 = 5 * MINUTE_MS;

/// What one [`Writer::apply`] call did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ApplyStats {
    /// Events with a sequence number above the run's `last_seq` (processed).
    pub applied: usize,
    /// Events skipped because their sequence number was already applied (replays).
    pub skipped: usize,
    /// Rows written (inserted, replaced, updated or deleted).
    pub rows: usize,
}

impl Writer {
    /// Applies a batch of output events of `run` in one transaction (docs/03 §10).
    ///
    /// Each body goes to its table; `runs.last_seq` becomes the largest sequence number,
    /// `runs.clock_ms` the latest event time, and each `SessionSummary` adds one to
    /// `sessions_done`. Events whose `seq` is not above the stored `last_seq` are skipped, so
    /// replaying a batch is harmless. `IntentCreated`, `BucketChanged` and `KillSwitchChanged`
    /// are not stored (orders carry their intent; the snapshot carries the kill state).
    pub fn apply(&mut self, run: &RunId, events: &[OutputEvent]) -> StoreResult<ApplyStats> {
        let result = self.apply_inner(run, events);
        if result.is_err() {
            // The transaction rolled back: forget the thinning state derived from it.
            if let Some(state) = self.runs.get_mut(run.as_str()) {
                state.pending_portfolio = None;
                state.last_bucket = None;
            }
        }
        result
    }

    /// [`Writer::apply`] without the state reset on failure.
    fn apply_inner(&mut self, run: &RunId, events: &[OutputEvent]) -> StoreResult<ApplyStats> {
        let tx = self.conn.transaction()?;
        let row: Option<(String, i64)> = tx
            .query_row(
                "SELECT mode, last_seq FROM runs WHERE run_id = ?1",
                [run.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((mode, last_seq)) = row else {
            return Err(StoreError::NotFound(format!("run {}", run.as_str())));
        };
        let state = self.runs.entry(run.as_str().to_owned()).or_default();
        let retention = state.retention.unwrap_or(if mode == "backtest" {
            Retention::Summary
        } else {
            Retention::Full
        });
        let mut batch = Batch {
            tx: &tx,
            run: run.as_str(),
            retention,
            state,
            stats: ApplyStats::default(),
        };
        let mut max_seq = last_seq;
        let mut clock: Option<i64> = None;
        let mut sessions = 0_i64;
        let mut closed = false;
        let mut batch_portfolio: Option<PortfolioSnapshot> = None;
        for ev in events {
            let seq = int(ev.seq.0)?;
            if seq <= max_seq {
                batch.stats.skipped += 1;
                continue;
            }
            max_seq = seq;
            clock = Some(clock.map_or(ev.ts.0, |c| c.max(ev.ts.0)));
            batch.stats.applied += 1;
            match &ev.body {
                OutputBody::Portfolio(p) => {
                    batch_portfolio = Some(p.clone());
                    batch.portfolio(p)?;
                }
                OutputBody::BurnInDone(b) => {
                    // Kept with every retention: `GET /runs/{id}` shows it.
                    let json = to_json(b)?;
                    let run_id = batch.run;
                    batch.exec(
                        "UPDATE runs SET burn_in = ?2 WHERE run_id = ?1",
                        params![run_id, json],
                    )?;
                }
                OutputBody::SessionSummary { .. } => {
                    sessions += 1;
                    closed = true;
                    batch.route(seq, ev)?;
                }
                _ => batch.route(seq, ev)?,
            }
        }
        if closed {
            batch.close_session(batch_portfolio)?;
        }
        if batch.stats.applied > 0 {
            batch.stats.rows += tx.execute(
                "UPDATE runs SET last_seq = ?2, clock_ms = MAX(COALESCE(clock_ms, ?3), ?3),
                   sessions_done = sessions_done + ?4 WHERE run_id = ?1",
                params![run.as_str(), max_seq, clock, sessions],
            )?;
        }
        let stats = batch.stats;
        tx.commit()?;
        Ok(stats)
    }
}

/// One batch in progress.
struct Batch<'a> {
    tx: &'a Transaction<'a>,
    run: &'a str,
    retention: Retention,
    state: &'a mut RunState,
    stats: ApplyStats,
}

impl Batch<'_> {
    /// Executes a cached statement and counts its rows.
    fn exec(&mut self, sql: &str, p: impl rusqlite::Params) -> StoreResult<()> {
        self.stats.rows += self.tx.prepare_cached(sql)?.execute(p)?;
        Ok(())
    }

    /// Routes one event (other than `Portfolio`) to its table.
    #[allow(clippy::too_many_lines)]
    fn route(&mut self, seq: i64, ev: &OutputEvent) -> StoreResult<()> {
        let run = self.run;
        let ts = ev.ts.0;
        if self.retention == Retention::Summary
            && !matches!(
                ev.body,
                OutputBody::TradeClosed(_) | OutputBody::SessionSummary { .. }
            )
        {
            return Ok(());
        }
        match &ev.body {
            OutputBody::DataFault { .. } => self.exec(
                "INSERT OR REPLACE INTO faults (run_id, seq, ts_ms, json) VALUES (?1, ?2, ?3, ?4)",
                params![run, seq, ts, to_json(ev)?],
            ),
            OutputBody::RegimeUpdated(r) => self.exec(
                "INSERT OR REPLACE INTO regimes (run_id, ts_ms, json) VALUES (?1, ?2, ?3)",
                params![run, r.as_of.0, to_json(r)?],
            ),
            OutputBody::ScreenerUpdated { candidates } => self.exec(
                "INSERT OR REPLACE INTO screener (run_id, ts_ms, json) VALUES (?1, ?2, ?3)",
                params![run, ts, to_json(candidates)?],
            ),
            OutputBody::InferenceUpdated(i) => self.exec(
                "INSERT OR REPLACE INTO inference (run_id, symbol_id, ts_ms, json) VALUES (?1, ?2, ?3, ?4)",
                params![run, i.symbol.0, i.as_of.0, to_json(i)?],
            ),
            OutputBody::PlanProposed(p) => self.exec(
                "INSERT OR REPLACE INTO plans (run_id, plan_id, symbol_id, created_ms, strategy, bucket, status, json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    run,
                    int(p.id.0)?,
                    p.symbol.0,
                    p.created.0,
                    p.strategy.id,
                    wire_str(&p.bucket)?,
                    wire_str(&p.status)?,
                    to_json(p)?
                ],
            ),
            OutputBody::PlanStatusChanged { plan, status, .. } => {
                let s = wire_str(status)?;
                self.exec(
                    "UPDATE plans SET status = ?3, json = json_set(json, '$.status', ?3)
                     WHERE run_id = ?1 AND plan_id = ?2",
                    params![run, int(plan.0)?, s],
                )
            }
            OutputBody::Abstained(a) => self.exec(
                "INSERT OR REPLACE INTO abstentions (run_id, seq, symbol_id, ts_ms, strategy, code, json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![run, seq, a.symbol.0, a.as_of.0, a.strategy.id, wire_str(&a.code)?, to_json(a)?],
            ),
            OutputBody::AllocationDecided(a) => self.exec(
                "INSERT OR REPLACE INTO allocations (run_id, plan_id, ts_ms, json) VALUES (?1, ?2, ?3, ?4)",
                params![run, int(a.plan.0)?, a.as_of.0, to_json(a)?],
            ),
            OutputBody::RiskDecided(d) => {
                let plan = match d.subject {
                    RiskSubject::Plan { plan } => Some(int(plan.0)?),
                    _ => None,
                };
                self.exec(
                    "INSERT OR REPLACE INTO decisions (run_id, decision_id, plan_id, ts_ms, approved, json)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![run, int(d.id.0)?, plan, d.as_of.0, d.approved, to_json(d)?],
                )
            }
            OutputBody::OrderUpdated(o) => self.exec(
                "INSERT OR REPLACE INTO orders (run_id, order_id, plan_id, symbol_id, status, created_ms, updated_ms, json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    run,
                    int(o.id.0)?,
                    o.intent.plan.map(|p| int(p.0)).transpose()?,
                    o.intent.symbol.0,
                    wire_str(&o.status)?,
                    o.created.0,
                    o.updated.0,
                    to_json(o)?
                ],
            ),
            OutputBody::Filled(f) => self.exec(
                "INSERT OR REPLACE INTO fills (run_id, fill_id, order_id, symbol_id, ts_ms, json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![run, int(f.id.0)?, int(f.order.0)?, f.symbol.0, f.ts.0, to_json(f)?],
            ),
            OutputBody::Ledger(l) => self.exec(
                "INSERT OR REPLACE INTO ledger (run_id, seq, ts_ms, kind, json) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![run, int(l.seq)?, l.ts.0, wire_str(&l.kind)?, to_json(l)?],
            ),
            OutputBody::PositionUpdated(p) if p.qty == 0 => self.exec(
                "DELETE FROM positions WHERE run_id = ?1 AND symbol_id = ?2",
                params![run, p.symbol.0],
            ),
            OutputBody::PositionUpdated(p) => self.exec(
                "INSERT OR REPLACE INTO positions (run_id, symbol_id, json) VALUES (?1, ?2, ?3)",
                params![run, p.symbol.0, to_json(p)?],
            ),
            OutputBody::TradeClosed(t) => self.exec(
                "INSERT OR REPLACE INTO trades (run_id, trade_id, symbol_id, strategy, bucket, exit_ms, net_micro, r, json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    run,
                    int(t.id.0)?,
                    t.symbol.0,
                    t.strategy.as_ref().map(|s| s.id.as_str()),
                    wire_str(&t.bucket)?,
                    t.exit_ts.0,
                    t.net.0,
                    t.r,
                    to_json(t)?
                ],
            ),
            OutputBody::PlanResolved(r) => self.exec(
                "INSERT OR REPLACE INTO resolutions (run_id, plan_id, json) VALUES (?1, ?2, ?3)",
                params![run, int(r.plan.0)?, to_json(r)?],
            ),
            OutputBody::SessionSummary { day, summary } => self.exec(
                "INSERT OR REPLACE INTO summaries (run_id, day, json) VALUES (?1, ?2, ?3)",
                params![run, wire_str(day)?, to_json(summary)?],
            ),
            OutputBody::Portfolio(_)
            | OutputBody::IntentCreated(_)
            | OutputBody::BucketChanged { .. }
            | OutputBody::KillSwitchChanged { .. }
            | OutputBody::BurnInDone(_) => Ok(()),
        }
    }

    /// Stores a portfolio snapshot if it opens a new 5-minute bucket (`Full` retention);
    /// otherwise keeps it as the pending snapshot for a session close.
    fn portfolio(&mut self, p: &PortfolioSnapshot) -> StoreResult<()> {
        let bucket = p.as_of.0.div_euclid(PORTFOLIO_EVERY_MS);
        if self.retention == Retention::Full {
            let last = match self.state.last_bucket {
                Some(b) => Some(b),
                None => self.last_stored_bucket()?,
            };
            if last.is_none_or(|b| bucket > b) {
                self.put_portfolio(p, false)?;
                self.state.pending_portfolio = None;
                return Ok(());
            }
        }
        self.state.pending_portfolio = Some(p.clone());
        Ok(())
    }

    /// Marks the session close: the batch's snapshot (or the pending one) is stored with
    /// `at_close = 1`; without either, the latest stored row is marked.
    fn close_session(&mut self, batch_portfolio: Option<PortfolioSnapshot>) -> StoreResult<()> {
        let snap = batch_portfolio.or_else(|| self.state.pending_portfolio.take());
        self.state.pending_portfolio = None;
        if let Some(p) = snap {
            self.put_portfolio(&p, true)
        } else {
            let run = self.run;
            self.exec(
                "UPDATE portfolio SET at_close = 1 WHERE run_id = ?1
                   AND ts_ms = (SELECT MAX(ts_ms) FROM portfolio WHERE run_id = ?1)",
                params![run],
            )
        }
    }

    /// Writes one portfolio row.
    fn put_portfolio(&mut self, p: &PortfolioSnapshot, at_close: bool) -> StoreResult<()> {
        let run = self.run;
        self.exec(
            "INSERT INTO portfolio (run_id, ts_ms, equity_micro, at_close, json) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (run_id, ts_ms) DO UPDATE SET equity_micro = excluded.equity_micro,
               at_close = MAX(at_close, excluded.at_close), json = excluded.json",
            params![run, p.as_of.0, p.equity.0, at_close, to_json(p)?],
        )?;
        let bucket = p.as_of.0.div_euclid(PORTFOLIO_EVERY_MS);
        self.state.last_bucket = Some(self.state.last_bucket.map_or(bucket, |b| b.max(bucket)));
        Ok(())
    }

    /// Bucket of the latest stored portfolio row of this run, if any.
    fn last_stored_bucket(&mut self) -> StoreResult<Option<i64>> {
        let ms: Option<i64> = self
            .tx
            .prepare_cached("SELECT MAX(ts_ms) FROM portfolio WHERE run_id = ?1")?
            .query_row([self.run], |r| r.get(0))?;
        let b = ms.map(|m| m.div_euclid(PORTFOLIO_EVERY_MS));
        self.state.last_bucket = b;
        Ok(b)
    }
}
