//! `GateState`: what the gate remembers between decisions.

use artha_core::ids::DecisionId;
use artha_core::ledger::KillState;
use artha_core::time::{SECOND_MS, TradingDay, Ts};
use std::collections::{BTreeSet, VecDeque};

/// Length of the order-rate window, milliseconds.
pub const ORDER_RATE_WINDOW_MS: i64 = 60 * SECOND_MS;

/// Gate memory: the kill switch, the order-rate window, idempotency keys seen, the daily-loss
/// block, the drawdown latch and the next decision id. Part of the kernel's run state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateState {
    kill: KillState,
    orders: VecDeque<Ts>,
    seen: BTreeSet<String>,
    blocked_day: Option<TradingDay>,
    drawdown_latched: bool,
    next_decision: u64,
}

impl Default for GateState {
    fn default() -> Self {
        Self::new()
    }
}

impl GateState {
    /// A fresh state: kill switch armed, nothing seen, decision ids from 1.
    pub fn new() -> Self {
        Self {
            kill: KillState::Armed,
            orders: VecDeque::new(),
            seen: BTreeSet::new(),
            blocked_day: None,
            drawdown_latched: false,
            next_decision: 1,
        }
    }

    /// The kill switch.
    pub fn kill(&self) -> &KillState {
        &self.kill
    }

    /// Engages the kill switch; returns false (and keeps the first reason) if already engaged.
    pub fn engage(&mut self, reason: &str, at: Ts) -> bool {
        if self.kill.is_engaged() {
            return false;
        }
        self.kill = KillState::Engaged {
            reason: reason.to_owned(),
            at,
        };
        true
    }

    /// Disarms the kill switch (console command); returns false if it was already armed.
    pub fn disarm(&mut self) -> bool {
        let was = self.kill.is_engaged();
        self.kill = KillState::Armed;
        was
    }

    /// True when the daily loss limit blocked new entries on `day`.
    pub fn entries_blocked(&self, day: TradingDay) -> bool {
        self.blocked_day == Some(day)
    }

    /// Blocks new entries for the rest of `day`; returns false if already blocked.
    pub fn block_entries(&mut self, day: TradingDay) -> bool {
        let was = self.entries_blocked(day);
        self.blocked_day = Some(day);
        !was
    }

    pub(crate) fn drawdown_latched(&self) -> bool {
        self.drawdown_latched
    }

    pub(crate) fn set_drawdown_latched(&mut self, on: bool) {
        self.drawdown_latched = on;
    }

    /// Orders recorded in the 60 s before `now` (`now − 60 s < ts ≤ now`).
    pub fn orders_in_window(&self, now: Ts) -> u32 {
        let from = now.plus_ms(-ORDER_RATE_WINDOW_MS);
        self.orders.iter().filter(|t| **t > from && **t <= now).count() as u32
    }

    /// Records one created order at `ts`; older entries leave the window.
    pub fn record_order(&mut self, ts: Ts) {
        let from = ts.plus_ms(-ORDER_RATE_WINDOW_MS);
        while self.orders.front().is_some_and(|t| *t <= from) {
            self.orders.pop_front();
        }
        self.orders.push_back(ts);
    }

    /// True when the idempotency key was approved before.
    pub fn seen(&self, key: &str) -> bool {
        self.seen.contains(key)
    }

    /// Marks an idempotency key as used.
    pub fn mark_seen(&mut self, key: &str) {
        self.seen.insert(key.to_owned());
    }

    /// Takes the next decision id (per-run sequence from 1).
    pub fn next_decision_id(&mut self) -> DecisionId {
        let id = DecisionId(self.next_decision);
        self.next_decision += 1;
        id
    }
}
