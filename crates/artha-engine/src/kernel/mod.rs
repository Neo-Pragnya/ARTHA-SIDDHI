//! The kernel: all run state and `step`, which runs the stages of docs/02 §4 in pipeline order.
//!
//! The state is split by stage so each stage module borrows only what it needs: [`Inputs`]
//! (configuration and the universe), [`MarketMemory`] (the latest released market data), [`Models`]
//! (features and inference state), [`ScanCache`] (the latest scan), [`Book`] (portfolio, broker,
//! gate, plans and orders) and [`Evaluation`] (counters, trades, the inference record).

mod state;
mod warm;

pub(crate) use state::{Book, Evaluation, Inputs, MarketMemory, Models, OrderRec, PlanRec, ScanCache};

use crate::emit::Emitter;
use crate::schedule::DayClock;
use crate::view::KernelView;
use artha_core::error::CoreError;
use artha_core::events::{InputEvent, OutputBody, OutputEvent};
use artha_core::market::{Bar, Quote, Universe};
use artha_core::run::{RunConfig, RunStatus};
use artha_core::time::Ts;
use artha_market::WarmupData;

/// The deterministic kernel of one run (docs/02 §3): no I/O, no clock, no unseeded randomness.
///
/// `step` is the only way its state changes; output events are appended in a fixed order.
#[derive(Debug)]
pub struct Kernel {
    pub(crate) inputs: Inputs,
    pub(crate) clock: DayClock,
    pub(crate) market: MarketMemory,
    pub(crate) models: Models,
    pub(crate) scan: ScanCache,
    pub(crate) book: Book,
    pub(crate) eval: Evaluation,
    pub(crate) emit: Emitter,
    pub(crate) status: RunStatus,
    /// The portfolio changed in this step (a snapshot is due at its end).
    pub(crate) pf_dirty: bool,
    /// Burn-in progress (docs/11 §8).
    pub(crate) burn_in: BurnIn,
}

/// Burn-in progress: sessions still to close, what they produced, the summary still to emit.
#[derive(Debug, Clone, Default)]
pub(crate) struct BurnIn {
    /// Burn-in sessions still to close; 0 once the reported sessions start.
    pub left: u32,
    /// Burn-in sessions closed.
    pub closed: u32,
    /// Burn-in shadow plans made.
    pub plans: u32,
    /// The summary, emitted first in the next step.
    pub done: Option<artha_core::events::BurnInSummary>,
}

impl Kernel {
    /// Builds the kernel from the run configuration, the universe and the warm-up history.
    /// `Environment::Live` is refused. (The warm-up is taken by value as docs/02 §3 specifies.)
    #[allow(clippy::needless_pass_by_value)]
    pub fn new(cfg: RunConfig, universe: Universe, warmup: WarmupData) -> Result<Self, CoreError> {
        cfg.env.ensure_allowed()?;
        warm::build(cfg, universe, &warmup)
    }

    /// Builds the kernel on a streamed warm-up (docs/02 §10): `warm_up` is handed a sink, calls it
    /// with each warm-up session's minute rows (`rows[i]`: symbol `i`'s bars, oldest session first)
    /// and returns the daily part of the warm-up. The models consume each session at once, so its
    /// bars can be dropped before the next is generated. Gives the same kernel as `Kernel::new` on the
    /// whole warm-up. `Environment::Live` is refused.
    pub fn from_streamed_warmup(
        cfg: RunConfig,
        universe: Universe,
        warm_up: impl FnOnce(&mut dyn FnMut(&[Vec<artha_core::market::Bar>])) -> WarmupData,
    ) -> Result<Self, CoreError> {
        cfg.env.ensure_allowed()?;
        let mut feed = warm::WarmFeed::new(&cfg, &universe);
        let warmup = warm_up(&mut |rows| feed.rows(rows));
        warm::build_fed(cfg, universe, &warmup, feed)
    }

    /// Advances by one input event; output events are appended to `out` in a fixed order.
    ///
    /// Events must arrive in non-decreasing `order_key` order; an event older than the last one is
    /// reported as a `DataFault` and skipped.
    pub fn step(&mut self, input: &InputEvent, out: &mut Vec<OutputEvent>) {
        let ts = input.ts();
        if self.clock.now.is_some_and(|now| ts < now) {
            let detail = format!(
                "{} at {ts} after {}",
                input_kind(input),
                self.clock.now.unwrap_or(ts)
            );
            self.fault(out, ts, None, "out_of_order_event", detail);
            return;
        }
        self.clock.now = Some(ts);
        if let Some(summary) = self.burn_in.done.take() {
            self.emit.push(out, ts, OutputBody::BurnInDone(summary));
        }
        match input {
            InputEvent::SessionOpen { day, ts } => {
                let _s = crate::stage!("session_open");
                self.on_session_open(*day, *ts, out);
            }
            InputEvent::HaltChange { halt } => self.on_halt(halt, out),
            InputEvent::Catalyst { item } => self.market.add_catalyst(item.clone()),
            InputEvent::MinuteClose { ts, bars, quotes } => self.on_minute_close(*ts, bars, quotes, out),
            InputEvent::Command { ts, cmd } => self.on_command(*ts, cmd, out),
            InputEvent::SessionClose { day, ts } => {
                let _s = crate::stage!("session_close");
                self.on_session_close(*day, *ts, out);
            }
        }
        self.end_of_step(ts, out);
    }

    /// True while the kernel steps through burn-in sessions (docs/11 §8): learning only, no trading.
    pub(crate) fn in_burn_in(&self) -> bool {
        self.burn_in.left > 0
    }

    /// Read-only view for queries (API snapshots, tests).
    pub fn view(&self) -> KernelView<'_> {
        KernelView::new(self)
    }

    /// One minute close: the eleven stages of docs/02 §4 in table order.
    fn on_minute_close(
        &mut self,
        ts: Ts,
        bars: &[(artha_core::ids::SymbolId, Bar)],
        quotes: &[(artha_core::ids::SymbolId, Quote)],
        out: &mut Vec<OutputEvent>,
    ) {
        let bars = self.clean_bars(ts, bars, out);
        self.market.on_quotes(quotes);
        let bucket_started = self.on_bucket_tick(ts, out);
        // 1. Broker simulation, 2. ledger and positions (and 11. trades closed by fills).
        {
            let _s = crate::stage!("broker");
            self.stage_broker(ts, &bars, quotes, out);
        }
        // 3. Position management.
        {
            let _s = crate::stage!("manage");
            self.stage_manage(ts, out);
        }
        // 4. Features.
        let interval = {
            let _s = crate::stage!("features");
            self.stage_features(ts, &bars, quotes);
            let interval = self.clock.scan_due(ts);
            if interval {
                self.stage_sample(ts);
            }
            interval
        };
        if interval || (bucket_started && self.clock.minute(ts).is_some()) {
            // 5. Screener, 6. inference, 7. strategies, 8. allocation, 9. risk gate, 10. order manager.
            {
                let _s = crate::stage!("screen");
                self.stage_screen(ts, out);
            }
            {
                let _s = crate::stage!("infer");
                self.stage_infer(ts, out);
            }
            let plans = {
                let _s = crate::stage!("propose");
                self.stage_propose(ts, out)
            };
            if !self.in_burn_in() {
                let decisions = {
                    let _s = crate::stage!("allocate");
                    self.stage_allocate(ts, &plans, out)
                };
                let _s = crate::stage!("gate");
                self.stage_gate_and_order(ts, &plans, &decisions, out);
            }
        }
        let _s = crate::stage!("checkpoints");
        self.stage_checkpoints(ts);
    }

    /// Common work after every step: loss limits, invariants (debug builds), the portfolio snapshot.
    fn end_of_step(&mut self, ts: Ts, out: &mut Vec<OutputEvent>) {
        if self.clock.in_session {
            let _s = crate::stage!("limits");
            self.apply_limits(ts, out);
        }
        if cfg!(debug_assertions) {
            self.check_invariants(ts, out);
        }
        if self.pf_dirty {
            self.emit_portfolio(ts, out);
        }
    }

    /// Emits a `DataFault`.
    pub(crate) fn fault(
        &mut self,
        out: &mut Vec<OutputEvent>,
        ts: Ts,
        symbol: Option<artha_core::ids::SymbolId>,
        code: &str,
        detail: String,
    ) {
        self.emit.push(
            out,
            ts,
            OutputBody::DataFault {
                symbol,
                code: code.to_owned(),
                detail,
            },
        );
    }

    /// Emits the portfolio snapshot (at most once per step).
    pub(crate) fn emit_portfolio(&mut self, ts: Ts, out: &mut Vec<OutputEvent>) {
        let snap = self.book.portfolio.snapshot(ts, self.book.gate.kill());
        self.book.last_snapshot = Some(snap.clone());
        self.emit.push(out, ts, OutputBody::Portfolio(snap));
        self.pf_dirty = false;
    }
}

fn input_kind(e: &InputEvent) -> &'static str {
    match e {
        InputEvent::SessionOpen { .. } => "session_open",
        InputEvent::MinuteClose { .. } => "minute_close",
        InputEvent::HaltChange { .. } => "halt_change",
        InputEvent::Catalyst { .. } => "catalyst",
        InputEvent::SessionClose { .. } => "session_close",
        InputEvent::Command { .. } => "command",
    }
}
