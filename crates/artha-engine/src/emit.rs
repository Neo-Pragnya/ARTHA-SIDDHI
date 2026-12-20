//! Numbering of output events: every body the kernel emits gets the next per-run sequence number.

use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::EventSeq;
use artha_core::time::Ts;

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
        out.push(OutputEvent {
            seq: EventSeq(self.next),
            ts,
            body,
        });
        self.next += 1;
    }

    /// The sequence number of the last event emitted (0 before the first).
    pub(crate) fn last_seq(&self) -> u64 {
        self.next - 1
    }
}
