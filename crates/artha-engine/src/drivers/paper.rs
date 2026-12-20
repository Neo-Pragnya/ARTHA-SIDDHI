//! The steppable paper-session driver: the shell paces it; commands are applied at step boundaries.
//! No async here: the shell's run task calls [`PaperSession::advance`] when its virtual clock allows.

use crate::drivers::backtest::market_for;
use crate::hasher::OutputHasher;
use crate::kernel::Kernel;
use crate::view::KernelView;
use artha_core::error::CoreError;
use artha_core::events::{Command, InputEvent, OutputEvent};
use artha_core::run::RunConfig;
use artha_core::time::Ts;
use artha_core::truth::TruthSession;
use artha_market::{MarketProvider, SyntheticMarket};
use std::collections::VecDeque;

/// How far one call to [`PaperSession::advance`] goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepUnit {
    /// One input event.
    Event,
    /// Through the next minute close.
    Minute,
    /// Through the next minute close with a focused scan.
    Scan,
    /// Until the bucket changes.
    Bucket,
    /// Through the next session close.
    Session,
}

/// A paper run: market, kernel, queued commands and the truth kept aside for the shell.
#[derive(Debug)]
pub struct PaperSession {
    market: SyntheticMarket,
    kernel: Kernel,
    pending: VecDeque<InputEvent>,
    commands: VecDeque<Command>,
    truth: Vec<TruthSession>,
    hasher: OutputHasher,
    exhausted: bool,
}

impl PaperSession {
    /// A session on the configuration's synthetic market, warmed up and ready before its first event.
    pub fn new(cfg: &RunConfig) -> Result<Self, CoreError> {
        Self::from_market(cfg, market_for(cfg)?)
    }

    /// A session on a given market.
    pub fn from_market(cfg: &RunConfig, mut market: SyntheticMarket) -> Result<Self, CoreError> {
        let universe = market.universe().clone();
        let warm = market.warmup();
        let kernel = Kernel::new(cfg.clone(), universe, warm)?;
        Ok(Self {
            market,
            kernel,
            pending: VecDeque::new(),
            commands: VecDeque::new(),
            truth: Vec::new(),
            hasher: OutputHasher::new(),
            exhausted: false,
        })
    }

    /// Queues a command; it is applied before the next input event.
    pub fn queue_command(&mut self, cmd: Command) {
        self.commands.push_back(cmd);
    }

    /// Time of the next input event, if any (loads the next session when needed).
    pub fn peek_ts(&mut self) -> Option<Ts> {
        self.fill();
        self.pending.front().map(InputEvent::ts)
    }

    /// True when every session has been stepped.
    pub fn is_finished(&mut self) -> bool {
        self.peek_ts().is_none() && self.commands.is_empty()
    }

    /// Advances by `unit`; returns false when nothing was left to step.
    pub fn advance(&mut self, unit: StepUnit, out: &mut Vec<OutputEvent>) -> bool {
        let start_bucket = self.kernel.view().bucket();
        let mut stepped = false;
        loop {
            self.apply_commands(out);
            self.fill();
            let Some(ev) = self.pending.pop_front() else {
                return stepped;
            };
            self.step(&ev, out);
            stepped = true;
            let v = self.kernel.view();
            let done = match (unit, &ev) {
                (StepUnit::Event, _)
                | (StepUnit::Minute, InputEvent::MinuteClose { .. })
                | (StepUnit::Session, InputEvent::SessionClose { .. }) => true,
                (StepUnit::Scan, InputEvent::MinuteClose { ts, .. }) => v.last_scan() == Some(*ts),
                (StepUnit::Bucket, _) => v.bucket() != start_bucket,
                _ => false,
            };
            if done {
                return true;
            }
        }
    }

    /// Steps every remaining event.
    pub fn run_to_end(&mut self, out: &mut Vec<OutputEvent>) {
        while self.advance(StepUnit::Session, out) {}
        self.apply_commands(out);
    }

    /// Read-only view of the kernel.
    pub fn view(&self) -> KernelView<'_> {
        self.kernel.view()
    }

    /// Hex SHA-256 of every output event emitted so far.
    pub fn output_hash(&self) -> String {
        self.hasher.hex()
    }

    /// Output events emitted so far.
    pub fn events_emitted(&self) -> u64 {
        self.hasher.count()
    }

    /// Takes the truth of the sessions generated so far (for the store; never for the kernel).
    pub fn take_truth(&mut self) -> Vec<TruthSession> {
        std::mem::take(&mut self.truth)
    }

    fn step(&mut self, ev: &InputEvent, out: &mut Vec<OutputEvent>) {
        let from = out.len();
        self.kernel.step(ev, out);
        self.hasher.update_all(&out[from..]);
    }

    fn apply_commands(&mut self, out: &mut Vec<OutputEvent>) {
        while let Some(cmd) = self.commands.pop_front() {
            let ts = if let Some(t) = self.kernel.view().clock() {
                t
            } else {
                self.fill();
                self.pending.front().map_or(Ts::EPOCH, InputEvent::ts)
            };
            self.step(&InputEvent::Command { ts, cmd }, out);
        }
    }

    fn fill(&mut self) {
        if self.pending.is_empty() && !self.exhausted {
            match self.market.next_session() {
                Some(s) => {
                    self.truth.push(s.truth);
                    self.pending.extend(s.events);
                }
                None => self.exhausted = true,
            }
        }
    }
}
