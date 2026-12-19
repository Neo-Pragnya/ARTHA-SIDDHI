//! Retained intraday bars: the last `max` sessions, contiguous and oldest first.

use crate::ring::Ring;
use artha_core::market::Bar;

/// Bars of the last `max` sessions in one vector; whole sessions are dropped from the front.
#[derive(Debug, Clone)]
pub(crate) struct History {
    bars: Vec<Bar>,
    starts: Ring<usize>,
}

impl History {
    /// Keeps `max` sessions; reserves room for `per_session` bars each.
    pub(crate) fn new(max: usize, per_session: usize) -> Self {
        let max = max.max(1);
        Self {
            bars: Vec::with_capacity((max + 1) * per_session),
            starts: Ring::new(max),
        }
    }

    /// Starts a session, dropping the oldest when `max` are held.
    pub(crate) fn start_session(&mut self) {
        if self.starts.back(0) == Some(self.bars.len()) {
            return; // the previous session received no bars
        }
        if self.starts.is_full() {
            let cut = self.starts.get(1).unwrap_or(self.bars.len());
            self.bars.drain(..cut);
            self.starts.pop_front();
            for _ in 0..self.starts.len() {
                if let Some(s) = self.starts.pop_front() {
                    self.starts.push(s - cut);
                }
            }
        }
        self.starts.push(self.bars.len());
    }

    /// Appends a completed bar.
    pub(crate) fn push(&mut self, b: Bar) {
        if self.starts.is_empty() {
            self.starts.push(0);
        }
        self.bars.push(b);
    }

    /// Retained bars, oldest first.
    pub(crate) fn as_slice(&self) -> &[Bar] {
        &self.bars
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use artha_core::samples;
    use artha_core::time::Ts;

    #[test]
    fn keeps_last_sessions() {
        let mut h = History::new(2, 4);
        for s in 0..5_i64 {
            h.start_session();
            for i in 0..3 {
                h.push(Bar {
                    ts: Ts(s * 100 + i),
                    ..samples::bar()
                });
            }
        }
        let ts: Vec<i64> = h.as_slice().iter().map(|b| b.ts.0).collect();
        assert_eq!(ts, vec![300, 301, 302, 400, 401, 402]);
        // Starting a session evicts the oldest; starting again with no bars in between does not.
        h.start_session();
        assert_eq!(h.as_slice().len(), 3);
        h.start_session();
        assert_eq!(h.as_slice().len(), 3);
    }
}
