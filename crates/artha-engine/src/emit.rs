//! Numbering of output events: every body the kernel emits gets the next per-run sequence number.

use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::EventSeq;
use artha_core::time::Ts;

/// Writes one output event to the log: the decision chain (plans, abstentions, allocations, gate decisions,
/// orders, fills, trades, resolutions) at `debug`, everything else at `trace`. Only called when enabled, so a
/// run without debug logging pays nothing for the JSON.
fn log_event(ev: &OutputEvent) {
    let chain = matches!(
        ev.body,
        OutputBody::PlanProposed(_)
            | OutputBody::PlanStatusChanged { .. }
            | OutputBody::Abstained(_)
            | OutputBody::AllocationDecided(_)
            | OutputBody::RiskDecided(_)
            | OutputBody::OrderUpdated(_)
            | OutputBody::Filled(_)
            | OutputBody::TradeClosed(_)
            | OutputBody::PlanResolved(_)
            | OutputBody::KillSwitchChanged { .. }
            | OutputBody::DataFault { .. }
    );
    let json = serde_json::to_value(&ev.body).unwrap_or_default();
    let kind = ev.body.kind();
    let ts = ev.ts.to_rfc3339();
    if chain {
        tracing::debug!(target: crate::EVENT_TARGET, seq = ev.seq.0, %ts, %kind, body = %json, "output event");
    } else {
        tracing::trace!(target: crate::EVENT_TARGET, seq = ev.seq.0, %ts, %kind, body = %json, "output event");
    }
}

/// Hands out `EventSeq` numbers (from 1) and appends numbered events to the caller's buffer.
#[derive(Debug, Clone)]
pub(crate) struct Emitter {
    next: u64,
}

impl Emitter {
    /// A numbering that starts at 1.
    pub(crate) fn new() -> Self {
        Self { next: 1 }
    }

    /// Appends `body` at `ts` with the next sequence number.
    pub(crate) fn push(&mut self, out: &mut Vec<OutputEvent>, ts: Ts, body: OutputBody) {
        let ev = OutputEvent {
            seq: EventSeq(self.next),
            ts,
            body,
        };
        if tracing::enabled!(target: crate::EVENT_TARGET, tracing::Level::DEBUG) {
            log_event(&ev);
        }
        out.push(ev);
        self.next += 1;
    }

    /// The sequence number of the last event emitted (0 before the first).
    pub(crate) fn last_seq(&self) -> u64 {
        self.next - 1
    }
}
