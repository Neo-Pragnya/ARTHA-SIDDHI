//! Stage 11 — evaluation (docs/11): closed trades, the 5-minute equity and exposure samples, the
//! session-close equity and the session summary.

use crate::kernel::Kernel;
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::plan::PlanStatus;
use artha_core::time::{TradingDay, Ts};
use artha_core::trade::{ExitReason, Trade};
use artha_eval::summarize;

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
}
