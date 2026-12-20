//! Capital buckets: per-session envelopes by time of day (docs/09 §3, docs/08 §2).

use crate::arith::ratio_floor;
use artha_core::config::{BucketWindow, Policy};
use artha_core::ledger::BucketState;
use artha_core::money::Money;
use artha_core::time::BucketId;

/// `floor(equity_at_open × weight_num / weight_den)` if the bucket is enabled, else 0 (micro-dollars).
pub fn envelope(window: &BucketWindow, equity_at_open: Money) -> Money {
    if window.enabled {
        ratio_floor(equity_at_open, window.weight_num, window.weight_den)
    } else {
        Money::ZERO
    }
}

/// One `BucketState` per policy bucket, in policy order, for the current session.
///
/// `envelope` is fixed at session open; `used` grows with each buy fill's notional and never
/// decreases during the session; `reserved` and `open_risk` are derived by the portfolio from the
/// working entries and positions; `realized_day` accumulates the net of the bucket's closed trades.
#[derive(Debug, Clone, Default)]
pub struct Buckets {
    states: Vec<BucketState>,
}

impl Buckets {
    /// Buckets for a session that opened with `equity_at_open`.
    pub fn open_session(policy: &Policy, equity_at_open: Money) -> Self {
        let states = policy
            .buckets
            .iter()
            .map(|w| BucketState {
                id: w.id,
                enabled: w.enabled,
                weight: w.weight(),
                envelope: envelope(w, equity_at_open),
                used: Money::ZERO,
                reserved: Money::ZERO,
                open_risk: Money::ZERO,
                realized_day: Money::ZERO,
            })
            .collect();
        Self { states }
    }

    /// All bucket states, in policy order.
    pub fn states(&self) -> &[BucketState] {
        &self.states
    }

    /// The state of bucket `id`, if configured.
    pub fn get(&self, id: BucketId) -> Option<&BucketState> {
        self.states.iter().find(|b| b.id == id)
    }

    fn get_mut(&mut self, id: BucketId) -> Option<&mut BucketState> {
        self.states.iter_mut().find(|b| b.id == id)
    }

    /// Adds a buy fill's notional to `used` (no effect for an unknown bucket).
    pub fn add_used(&mut self, id: BucketId, notional: Money) {
        if let Some(b) = self.get_mut(id) {
            b.used += notional;
        }
    }

    /// Adds a closed trade's net result to `realized_day`.
    pub fn add_realized(&mut self, id: BucketId, net: Money) {
        if let Some(b) = self.get_mut(id) {
            b.realized_day += net;
        }
    }

    /// Replaces the derived `reserved` and `open_risk` of every bucket with `f(id)`.
    pub fn set_derived(&mut self, f: impl Fn(BucketId) -> (Money, Money)) {
        for b in &mut self.states {
            (b.reserved, b.open_risk) = f(b.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelopes_follow_weights_and_switches() {
        let policy = Policy::default();
        let b = Buckets::open_session(&policy, Money::from_dollars(110_000.0));
        let env = |id| b.get(id).unwrap().envelope;
        assert_eq!(env(BucketId::Open), Money::from_dollars(25_000.0));
        assert_eq!(env(BucketId::LateMorning), Money::from_dollars(15_000.0));
        assert_eq!(env(BucketId::Premarket), Money::ZERO, "disabled");
        assert_eq!(env(BucketId::Overnight), Money::ZERO, "disabled");
        assert_eq!(env(BucketId::Observation), Money::ZERO, "weight 0");
        let total: Money = b.states().iter().map(|s| s.envelope).sum();
        assert_eq!(total, Money::from_dollars(75_000.0));
    }
}
