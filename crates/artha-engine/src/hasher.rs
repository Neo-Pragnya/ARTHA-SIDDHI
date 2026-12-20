//! The output-stream hasher of the determinism tests (docs/13 §3): SHA-256 over the serialised events.

use artha_core::events::OutputEvent;
use sha2::{Digest, Sha256};

/// SHA-256 over the JSON of every output event, one line each (`json ‖ '\n'`), in stream order.
///
/// An event that cannot be serialised (a non-finite number in a strict field) is hashed by its debug
/// form and counted in [`OutputHasher::errors`], so a determinism test still compares and can also
/// assert that the stream was clean.
#[derive(Debug, Clone, Default)]
pub struct OutputHasher {
    sha: Sha256,
    count: u64,
    errors: u64,
}

impl OutputHasher {
    /// An empty hasher.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one event.
    pub fn update(&mut self, ev: &OutputEvent) {
        if let Ok(bytes) = serde_json::to_vec(ev) {
            self.sha.update(&bytes);
        } else {
            self.errors += 1;
            self.sha.update(format!("{ev:?}").as_bytes());
        }
        self.sha.update(b"\n");
        self.count += 1;
    }

    /// Adds every event of a slice, in order.
    pub fn update_all(&mut self, evs: &[OutputEvent]) {
        for ev in evs {
            self.update(ev);
        }
    }

    /// Events hashed so far.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// Events that could not be serialised.
    pub fn errors(&self) -> u64 {
        self.errors
    }

    /// The hex digest of everything hashed so far (the hasher keeps going).
    pub fn hex(&self) -> String {
        hex::encode(self.sha.clone().finalize())
    }
}

/// The hex SHA-256 of a whole event stream.
pub fn hash_events(evs: &[OutputEvent]) -> String {
    let mut h = OutputHasher::new();
    h.update_all(evs);
    h.hex()
}
