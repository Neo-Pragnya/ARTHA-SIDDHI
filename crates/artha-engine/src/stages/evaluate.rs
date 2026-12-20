//! Stage 11 — evaluation (docs/11): closed trades, the 5-minute equity and exposure samples, the
//! session-close equity and the session summary.

use crate::kernel::Kernel;
use artha_core::events::{BurnInSummary, OutputBody, OutputEvent, StrategyCases};
use artha_core::plan::{AbstainCode, PlanStatus, StrategyRef};
use artha_core::time::{TradingDay, Ts};
use artha_core::trade::{ExitReason, ShadowOutcome, Trade};
use artha_eval::{InferenceRecord, RunCounts, summarize};
use std::collections::BTreeMap;

impl Kernel {
    /// A position closed: emit the trade, close its plan, remember a stop-out.
    pub(crate) fn trade_closed(&mut self, ts: Ts, t: Trade, out: &mut Vec<OutputEvent>) {
        let s = t.symbol.index();
        if t.exit_reason == ExitReason::Stop
            && let Some(slot) = self.book.last_stop_out.get_mut(s)
        {
            *slot = Some(ts);
        }
        if let Some(pid) = t.plan {
            self.set_plan_status(
                ts,
                pid,
                PlanStatus::Closed,
                Some(format!("{:?}", t.exit_reason)),
                out,
            );
        }
        self.eval.trades.push(t.clone());
        self.emit.push(out, ts, OutputBody::TradeClosed(t));
    }

    /// At each scan minute: the equity and gross-exposure samples (a snapshot is emitted).
    pub(crate) fn stage_sample(&mut self, ts: Ts) {
        let snap = self.book.portfolio.snapshot(ts, self.book.gate.kill());
        self.eval.equity_intraday.push((ts, snap.equity));
        self.eval.counts.gross_exposure.push((ts, snap.gross_exposure));
        self.pf_dirty = true;
    }

    /// Session close: equity `E_d` and the `SessionSummary`.
    pub(crate) fn close_evaluation(&mut self, day: TradingDay, ts: Ts, out: &mut Vec<OutputEvent>) {
        self.eval.equity_daily.push((day, self.book.portfolio.equity()));
        self.eval.counts.as_of = ts;
        let summary = summarize(
            &self.eval.trades,
            &self.eval.equity_daily,
            &self.eval.equity_intraday,
            &self.eval.counts,
            self.inputs.cfg.seed,
        );
        self.eval.summary = Some(summary.clone());
        self.emit
            .push(out, ts, OutputBody::SessionSummary { day, summary });
        self.pf_dirty = true;
    }

    /// After the close of a burn-in session: on the last one, every trading statistic restarts
    /// (counts, trades, equity series, the inference record, the summary) and the burn-in summary is
    /// queued for the next step. Calibration cases and resolutions are kept.
    pub(crate) fn close_burn_in_session(&mut self, ts: Ts) {
        self.burn_in.left -= 1;
        self.burn_in.closed += 1;
        if self.burn_in.left > 0 {
            return;
        }
        let mut by: BTreeMap<StrategyRef, StrategyCases> = BTreeMap::new();
        let (mut entered, mut resolved) = (0, 0);
        for (plan, res) in &self.eval.resolutions {
            if plan.shadow_reason != Some(AbstainCode::BurnIn) {
                continue;
            }
            resolved += 1;
            if res.outcome == ShadowOutcome::NotEntered {
                continue;
            }
            entered += 1;
            let c = by.entry(plan.strategy.clone()).or_insert_with(|| StrategyCases {
                strategy: plan.strategy.clone(),
                entered: 0,
                target: 0,
                stop: 0,
                timeout: 0,
            });
            c.entered += 1;
            match res.outcome {
                ShadowOutcome::Target => c.target += 1,
                ShadowOutcome::Stop => c.stop += 1,
                ShadowOutcome::Timeout => c.timeout += 1,
                ShadowOutcome::NotEntered => {}
            }
        }
        self.burn_in.done = Some(BurnInSummary {
            sessions: self.burn_in.closed,
            plans: self.burn_in.plans,
            entered,
            resolved,
            by_strategy: by.into_values().collect(),
        });
        let e = &mut self.eval;
        e.counts = RunCounts::new(ts, self.inputs.cfg.starting_cash);
        e.trades.clear();
        e.equity_daily.clear();
        e.equity_intraday.clear();
        e.record = InferenceRecord::default();
        e.summary = None;
    }
}
