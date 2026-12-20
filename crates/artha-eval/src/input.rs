//! Inputs of `summarize` and `groups` that are not in `artha-core`: run counters and grouping keys.

use artha_core::money::Money;
use artha_core::plan::{AbstainCode, TradePlan};
use artha_core::risk::RiskCode;
use artha_core::time::Ts;
use artha_core::trade::{PlanResolution, ShadowOutcome, Trade};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Shadow-resolution tally of entered plans, for "target accuracy" (docs/11 §3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ShadowTally {
    /// Proposed plans whose shadow resolution entered (`Target`, `Stop` or `Timeout`).
    pub entered: u32,
    /// Of those, plans that reached the first target.
    pub target: u32,
    /// Sum of the stated `p_target.p` over the entered plans.
    pub p_target_sum: f64,
}

impl ShadowTally {
    /// Tallies the entered resolutions of `(plan, resolution)` pairs.
    pub fn from_resolutions(resolutions: &[(TradePlan, PlanResolution)]) -> Self {
        let mut t = Self::default();
        for (plan, res) in resolutions {
            t.add(plan, res);
        }
        t
    }

    /// Adds one plan and its resolution (ignored when it never entered).
    pub fn add(&mut self, plan: &TradePlan, res: &PlanResolution) {
        // A statement about proposed plans: shadow plans are calibration cases, not proposals.
        if res.outcome == ShadowOutcome::NotEntered || plan.shadow_reason.is_some() {
            return;
        }
        self.entered += 1;
        if res.outcome == ShadowOutcome::Target {
            self.target += 1;
        }
        self.p_target_sum += plan.outcome.p_target.p;
    }
}

/// Run counters the engine keeps alongside the trades and equity series (input of `summarize`).
///
/// `start_equity` is `E_0` of docs/11 §3; the daily equity series passed to `summarize` holds the
/// session closes `E_1..E_D` only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunCounts {
    /// Time the summary describes.
    pub as_of: Ts,
    /// Starting cash `E_0`.
    pub start_equity: Money,
    /// Plans proposed by strategies.
    pub plans_proposed: u32,
    /// Plans funded (sized and approved).
    pub plans_funded: u32,
    /// Plans whose entry filled.
    pub plans_entered: u32,
    /// Abstentions by code.
    pub abstentions: BTreeMap<AbstainCode, u32>,
    /// Risk rejections by code.
    pub rejections: BTreeMap<RiskCode, u32>,
    /// Entry quantity submitted, shares.
    pub entry_qty_submitted: i64,
    /// Entry quantity filled, shares.
    pub entry_qty_filled: i64,
    /// Spread and impact paid over all fills (fees come from the trades).
    pub spread_impact_cost: Money,
    /// Sum of buy notional over all fills.
    pub buy_notional: Money,
    /// Gross exposure samples over session minutes, at the timestamps of the intraday equity series.
    pub gross_exposure: Vec<(Ts, Money)>,
    /// Shadow-resolution tally for target accuracy; when empty the trades' own `hit_target` is used.
    pub shadow: ShadowTally,
}

impl RunCounts {
    /// Counters with nothing recorded yet.
    pub fn new(as_of: Ts, start_equity: Money) -> Self {
        Self {
            as_of,
            start_equity,
            plans_proposed: 0,
            plans_funded: 0,
            plans_entered: 0,
            abstentions: BTreeMap::new(),
            rejections: BTreeMap::new(),
            entry_qty_submitted: 0,
            entry_qty_filled: 0,
            spread_impact_cost: Money::ZERO,
            buy_notional: Money::ZERO,
            gross_exposure: Vec::new(),
            shadow: ShadowTally::default(),
        }
    }

    /// Counts one abstention.
    pub fn record_abstention(&mut self, code: AbstainCode) {
        *self.abstentions.entry(code).or_insert(0) += 1;
    }

    /// Counts one risk rejection.
    pub fn record_rejection(&mut self, code: RiskCode) {
        *self.rejections.entry(code).or_insert(0) += 1;
    }
}

/// Key by which `groups` splits trades (docs/11 §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupBy {
    /// Strategy id (`"manual"` for trades without one).
    Strategy,
    /// Capital bucket.
    Bucket,
    /// Market regime at entry.
    Regime,
    /// Thesis (`"none"` for trades without one).
    Thesis,
    /// Exit reason.
    ExitReason,
    /// Session (ET date of the exit, `YYYY-MM-DD`).
    Session,
}

impl GroupBy {
    /// Every key, in the order reports list them.
    pub const ALL: [GroupBy; 6] = [
        GroupBy::Strategy,
        GroupBy::Bucket,
        GroupBy::Regime,
        GroupBy::Thesis,
        GroupBy::ExitReason,
        GroupBy::Session,
    ];

    /// Wire name of the key, as used in `GroupSet::by`.
    pub fn as_str(self) -> &'static str {
        match self {
            GroupBy::Strategy => "strategy",
            GroupBy::Bucket => "bucket",
            GroupBy::Regime => "regime",
            GroupBy::Thesis => "thesis",
            GroupBy::ExitReason => "exit_reason",
            GroupBy::Session => "session",
        }
    }

    /// The group value of one trade under this key.
    pub fn key_of(self, trade: &Trade, session: artha_core::time::TradingDay) -> String {
        match self {
            GroupBy::Strategy => trade
                .strategy
                .as_ref()
                .map_or_else(|| "manual".to_owned(), |s| s.id.clone()),
            GroupBy::Bucket => wire_name(&trade.bucket),
            GroupBy::Regime => wire_name(&trade.regime),
            GroupBy::Thesis => trade.thesis.as_ref().map_or_else(|| "none".to_owned(), wire_name),
            GroupBy::ExitReason => wire_name(&trade.exit_reason),
            GroupBy::Session => session.to_string(),
        }
    }
}

/// The snake_case wire name of a unit enum value.
pub(crate) fn wire_name<T: Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => s,
        Ok(other) => other.to_string(),
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use artha_core::inference::PatternKind;
    use artha_core::samples;
    use artha_core::time::TradingDay;

    #[test]
    fn keys_use_wire_names() {
        let t = samples::trade();
        let d = TradingDay::from_ymd(2025, 1, 2).unwrap();
        assert_eq!(GroupBy::Strategy.key_of(&t, d), "orb_breakout");
        assert_eq!(GroupBy::Bucket.key_of(&t, d), "open");
        assert_eq!(GroupBy::Regime.key_of(&t, d), "chop");
        assert_eq!(GroupBy::Thesis.key_of(&t, d), "trend_up");
        assert_eq!(GroupBy::ExitReason.key_of(&t, d), "target");
        assert_eq!(GroupBy::Session.key_of(&t, d), "2025-01-02");
        let manual = Trade {
            strategy: None,
            thesis: None,
            ..t
        };
        assert_eq!(GroupBy::Strategy.key_of(&manual, d), "manual");
        assert_eq!(GroupBy::Thesis.key_of(&manual, d), "none");
        assert_eq!(wire_name(&PatternKind::PlungeRecover), "plunge_recover");
    }

    #[test]
    fn shadow_tally_counts_entered_only() {
        let plan = samples::plan();
        let hit = samples::resolution();
        let miss = PlanResolution {
            outcome: ShadowOutcome::NotEntered,
            ..hit
        };
        let stop = PlanResolution {
            outcome: ShadowOutcome::Stop,
            ..hit
        };
        let t = ShadowTally::from_resolutions(&[(plan.clone(), hit), (plan.clone(), miss), (plan, stop)]);
        assert_eq!(t.entered, 2);
        assert_eq!(t.target, 1);
    }
}
