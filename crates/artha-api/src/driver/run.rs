//! The driver loop: wait for the virtual clock, step, publish, persist, broadcast.

use super::pacing::Pacer;
use super::snapshot::{Snapshot, SnapshotExtras};
use super::{ActiveRun, DriverMsg, step_unit};
use crate::dto::{ClockAction, ClockCommand};
use crate::hub::{HubMsg, HubSender};
use crate::store::StoreHandle;
use artha_core::eval::EvalSummary;
use artha_core::events::{Command, OutputBody, OutputEvent};
use artha_core::run::RunStatus;
use artha_core::time::Ts;
use artha_core::truth::TruthSession;
use artha_engine::{KernelView, PaperSession, StepUnit};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

/// Longest wait between looks at the inbox while idle.
const IDLE_WAIT: Duration = Duration::from_millis(250);
/// Longest wait between looks at the inbox while pacing.
const PACE_WAIT: Duration = Duration::from_millis(20);
/// A snapshot is published at least this often while stepping.
const PUBLISH_EVERY: Duration = Duration::from_millis(50);
/// Store batches are flushed at least this often while stepping.
const FLUSH_EVERY: Duration = Duration::from_millis(100);
/// Store batches are flushed once they hold this many events.
const FLUSH_EVENTS: usize = 4096;

/// The evaluation of a run so far (docs/11 §3), from the kernel's trades, equity and counters.
pub fn evaluation(view: KernelView<'_>) -> EvalSummary {
    artha_eval::summarize(
        view.trades(),
        view.equity_daily(),
        view.equity_intraday(),
        view.counts(),
        view.config().seed,
    )
}

/// State of one driver thread.
pub(crate) struct Driver {
    session: PaperSession,
    run: Arc<ActiveRun>,
    rx: Receiver<DriverMsg>,
    store: StoreHandle,
    hub: HubSender,
    extras: SnapshotExtras,
    pacer: Pacer,
    speed: u32,
    paused: bool,
    status: RunStatus,
    pending_steps: VecDeque<StepUnit>,
    out: Vec<OutputEvent>,
    store_buf: Vec<OutputEvent>,
    last_flush: Instant,
    last_publish: Instant,
    dirty: bool,
    version: u64,
    truth: Vec<TruthSession>,
    truth_stored: usize,
    trades_seen: usize,
    sessions_seen: u32,
}

impl Driver {
    pub(crate) fn new(
        session: PaperSession,
        run: Arc<ActiveRun>,
        rx: Receiver<DriverMsg>,
        store: StoreHandle,
        hub: HubSender,
        extras: SnapshotExtras,
    ) -> Self {
        Self {
            session,
            run,
            rx,
            store,
            hub,
            extras,
            pacer: Pacer::default(),
            speed: 60,
            paused: true,
            status: RunStatus::Created,
            pending_steps: VecDeque::new(),
            out: Vec::new(),
            store_buf: Vec::new(),
            last_flush: Instant::now(),
            last_publish: Instant::now(),
            dirty: false,
            version: 0,
            truth: Vec::new(),
            truth_stored: 0,
            trades_seen: 0,
            sessions_seen: 0,
        }
    }

    /// Runs until the run completes or is stopped, then flushes and exits.
    pub(crate) fn run(mut self) {
        loop {
            let wait = self.wait_time();
            let msg = if wait.is_zero() {
                match self.rx.try_recv() {
                    Ok(m) => Some(m),
                    Err(TryRecvError::Empty) => None,
                    Err(TryRecvError::Disconnected) => break,
                }
            } else {
                self.idle();
                match self.rx.recv_timeout(wait) {
                    Ok(m) => Some(m),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            };
            if let Some(m) = msg {
                if !self.handle(m) {
                    self.finish(RunStatus::Interrupted);
                    return;
                }
                continue;
            }
            if let Some(unit) = self.pending_steps.pop_front() {
                self.step(unit);
            } else if !self.paused && self.due() {
                self.step(StepUnit::Event);
            }
            if self.session.is_finished() {
                let end = match self.session.view().status() {
                    RunStatus::Halted => RunStatus::Halted,
                    _ => RunStatus::Completed,
                };
                self.finish(end);
                return;
            }
        }
        self.finish(RunStatus::Interrupted);
    }

    /// How long to block on the inbox before the next step.
    fn wait_time(&mut self) -> Duration {
        if !self.pending_steps.is_empty() {
            return Duration::ZERO;
        }
        if self.paused {
            return IDLE_WAIT;
        }
        let Some(next) = self.session.peek_ts() else {
            return Duration::ZERO;
        };
        let clock = self.session.view().clock();
        self.pacer
            .wait(Instant::now(), clock, next, self.speed)
            .min(PACE_WAIT)
    }

    /// True when the next event's wall time has come.
    fn due(&mut self) -> bool {
        match self.session.peek_ts() {
            None => true,
            Some(next) => {
                let clock = self.session.view().clock();
                self.pacer.wait(Instant::now(), clock, next, self.speed).is_zero()
            }
        }
    }

    /// Applies one message; false for `stop`.
    fn handle(&mut self, msg: DriverMsg) -> bool {
        match msg {
            DriverMsg::Clock(c) => return self.clock(c),
            DriverMsg::Command(cmd) => {
                if let Command::SetStrategyEnabled { id, enabled } = &cmd
                    && let Some(v) = self.extras.strategies_enabled.get_mut(id)
                {
                    *v = *enabled;
                    self.dirty = true;
                }
                self.session.queue_command(cmd);
            }
            DriverMsg::Reveal(day, reply) => {
                self.collect_truth();
                let found = self.truth.iter().find(|t| t.day == day).cloned();
                if found.is_some() && !self.extras.truth_revealed {
                    self.extras.truth_revealed = true;
                    let run = self.run.config.id.clone();
                    let _ = self
                        .store
                        .call_blocking(move |w| w.set_truth_revealed(&run).map_err(|e| e.to_string()));
                    self.publish();
                }
                let _ = reply.send(found);
            }
        }
        true
    }

    fn clock(&mut self, c: ClockCommand) -> bool {
        self.pacer.reset();
        match c.action {
            ClockAction::Play => {
                if let Some(s) = c.speed {
                    self.speed = s;
                }
                self.paused = false;
                self.pending_steps.clear();
                self.set_status(RunStatus::Running);
            }
            ClockAction::Pause => {
                if let Some(s) = c.speed {
                    self.speed = s;
                }
                self.paused = true;
                self.pending_steps.clear();
                self.set_status(RunStatus::Paused);
            }
            ClockAction::Step => {
                self.paused = true;
                self.pending_steps.push_back(step_unit(c.step));
                self.set_status(RunStatus::Paused);
            }
            ClockAction::Stop => return false,
        }
        self.dirty = true;
        true
    }

    fn set_status(&mut self, status: RunStatus) {
        if self.status == status {
            return;
        }
        self.status = status;
        let run = self.run.config.id.clone();
        let _ = self
            .store
            .call_blocking(move |w| w.set_run_status(&run, status).map_err(|e| e.to_string()));
        let at = self.session.view().clock();
        let _ = self.hub.send(HubMsg::Status { status, at });
    }

    /// One advance of the session.
    fn step(&mut self, unit: StepUnit) {
        self.out.clear();
        let _run =
            tracing::info_span!("run", run = %self.run.config.id, seed = self.run.config.seed).entered();
        let t0 = Instant::now();
        self.session.advance(unit, &mut self.out);
        self.run.stats.record(t0.elapsed(), self.out.len());
        let view = self.session.view();
        let bars = self.run.update_bars(view);
        let session_closed = view.sessions_done() > self.sessions_seen;
        if view.trades().len() != self.trades_seen || session_closed {
            self.trades_seen = view.trades().len();
            self.extras.evaluation = Arc::new(evaluation(view));
        }
        if session_closed {
            self.sessions_seen = view.sessions_done();
            self.on_session_close();
        }
        if !self.out.is_empty() || !bars.is_empty() {
            let events = Arc::new(self.out.clone());
            let _ = self.hub.send(HubMsg::Step { events, bars });
        }
        let kill_changed = self
            .out
            .iter()
            .any(|e| matches!(e.body, OutputBody::KillSwitchChanged { .. }));
        self.store_buf.append(&mut self.out);
        self.dirty = true;
        if session_closed
            || kill_changed
            || self.store_buf.len() >= FLUSH_EVENTS
            || self.last_flush.elapsed() >= FLUSH_EVERY
        {
            self.flush();
        }
        if self.last_publish.elapsed() >= PUBLISH_EVERY {
            self.publish();
        }
    }

    /// Stores the truth of newly closed sessions and refreshes the truth report.
    fn on_session_close(&mut self) {
        self.collect_truth();
        let done = (self.sessions_seen as usize).min(self.truth.len());
        for t in &self.truth[self.truth_stored..done] {
            let run = self.run.config.id.clone();
            let t = t.clone();
            let _ = self
                .store
                .call_blocking(move |w| w.put_truth(&run, &t).map_err(|e| e.to_string()));
        }
        self.truth_stored = done;
        let view = self.session.view();
        let report = artha_eval::truth_report(&self.truth[..done], view.inference_record());
        self.extras.truth_report = Some(Arc::new(report));
    }

    fn collect_truth(&mut self) {
        self.truth.extend(self.session.take_truth());
    }

    /// Before blocking: flush and publish what changed.
    fn idle(&mut self) {
        if !self.store_buf.is_empty() {
            self.flush();
        }
        if self.dirty {
            self.publish();
        }
    }

    fn flush(&mut self) {
        let batch = std::mem::take(&mut self.store_buf);
        self.store.apply_blocking(&self.run.config.id, batch);
        self.last_flush = Instant::now();
    }

    fn publish(&mut self) {
        self.version += 1;
        let view = self.session.view();
        let snap = Snapshot::build(
            &view,
            &self.run.config,
            &self.run.universe,
            self.version,
            self.speed,
            self.paused,
            self.status,
            &self.extras,
        );
        self.run.publish(snap);
        self.last_publish = Instant::now();
        self.dirty = false;
    }

    /// Final flush, status and snapshot; the run stays readable as the current run.
    fn finish(&mut self, status: RunStatus) {
        self.paused = true;
        self.flush();
        self.set_status(status);
        let _ = self.store.flush_blocking();
        self.publish();
        self.run.mark_finished();
        tracing::info!(run = %self.run.config.id, ?status, clock = ?self.session.view().clock().map(Ts::to_rfc3339), "run finished");
    }
}
