//! What a strategy reads (`StrategyContext`) and what it returns (`Proposal`, `PlanDraft`) — docs/08 §1.

use artha_core::prelude::*;

/// Everything a strategy may read when it proposes; strategies are pure functions of this.
#[derive(Debug, Clone, Copy)]
pub struct StrategyContext<'a> {
    /// Scan time (the last completed minute close).
    pub as_of: Ts,
    /// Trading day.
    pub day: TradingDay,
    /// Capital bucket at `as_of`, if any (enabled or not; the registry filters).
    pub bucket: Option<BucketId>,
    /// Minutes since the regular open.
    pub minute_of_session: u16,
    /// The symbol.
    pub symbol: &'a SymbolInfo,
    /// Its features at `as_of`.
    pub features: &'a FeatureSet,
    /// Its screener candidate.
    pub candidate: &'a ScreenerCandidate,
    /// Its inference (regime, volatility, abstention).
    pub inference: &'a InferenceResult,
    /// Day-type probabilities and the mean drift path (docs/07 §4.3).
    pub day_type: &'a DayTypePosterior,
    /// Session boundaries of `day` (early closes included).
    pub session: &'a SessionBounds,
    /// Cost model, for the per-share cost estimate (docs/10 §5).
    pub cost: &'a ExecConfig,
    /// Everything must be flat by this instant (`Policy::flat_by` on `day`); caps every time stop.
    pub flat_by: Ts,
    /// Share count the risk budget would buy at a stop one ATR away (docs/10 §5); supplied by the kernel.
    pub qty_hint: f64,
    /// The symbol has an open position.
    pub has_position: bool,
    /// This strategy already has a live plan on this symbol.
    pub has_live_plan: bool,
    /// Most recent stop-out on this symbol today.
    pub last_stop_out: Option<Ts>,
}

impl StrategyContext<'_> {
    /// Calibrated probability `p` of an intraday day type; `None` for a multi-day kind.
    pub fn p(&self, kind: PatternKind) -> Option<f64> {
        let i = PatternKind::INTRADAY.iter().position(|k| *k == kind)?;
        artha_core::num::finite(self.day_type.probs[i].p)
    }

    /// The forecast daily sigma (fraction) when it is finite and positive.
    pub fn sigma_day(&self) -> Option<f64> {
        let s = self.inference.vol.sigma_day;
        (s.is_finite() && s > 0.0).then_some(s)
    }

    /// `x / sigma_day` when both exist.
    pub fn per_sigma(&self, x: Option<f64>) -> Option<f64> {
        Some(x? / self.sigma_day()?)
    }
}

/// A trade plan without id, outcome and status — the kernel fills those (docs/08 §1).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PlanDraft {
    /// Symbol.
    pub symbol: SymbolId,
    /// Creation time (the scan time).
    pub created: Ts,
    /// Strategy and version.
    pub strategy: StrategyRef,
    /// Bucket whose envelope the plan uses.
    pub bucket: BucketId,
    /// Direction (always `Long` in Phase 1).
    pub side: Side,
    /// The day type the plan bets on.
    pub thesis: PatternKind,
    /// How to enter.
    pub entry: EntrySpec,
    /// Last completed close the plan was built from, dollars.
    pub ref_px: f64,
    /// Protective stop, dollars.
    pub stop_px: f64,
    /// Targets, ascending; fractions sum to 1.
    pub targets: Vec<Target>,
    /// Entry not filled by then → expired.
    pub expiry: Ts,
    /// Position still open then → exit at market.
    pub time_stop: Ts,
    /// Planned entry price − stop, dollars per share, > 0.
    pub r_per_share: f64,
    /// Estimated round-trip cost, dollars per share.
    pub est_cost_per_share: f64,
    /// Stable invalidation codes.
    pub invalidation: Vec<String>,
    /// The checks behind the plan.
    pub evidence: Vec<Evidence>,
}

impl PlanDraft {
    /// The planned entry price, dollars: the limit, the stop-limit trigger, or `ref_px` for a market entry.
    pub fn entry_px(&self) -> f64 {
        match self.entry {
            EntrySpec::Market => self.ref_px,
            EntrySpec::Limit { px } => px,
            EntrySpec::StopLimit { trigger, .. } => trigger,
        }
    }

    /// Minutes from creation to the time stop: the horizon of the outcome estimate.
    pub fn horizon_min(&self) -> u32 {
        self.time_stop.minutes_since(self.created).max(0) as u32
    }

    /// The full plan, status `Proposed`, once the kernel has an id and the outcome estimate.
    pub fn into_plan(self, id: PlanId, outcome: OutcomeEstimate) -> TradePlan {
        TradePlan {
            id,
            symbol: self.symbol,
            created: self.created,
            strategy: self.strategy,
            bucket: self.bucket,
            side: self.side,
            thesis: self.thesis,
            entry: self.entry,
            ref_px: self.ref_px,
            stop_px: self.stop_px,
            targets: self.targets,
            expiry: self.expiry,
            time_stop: self.time_stop,
            r_per_share: self.r_per_share,
            est_cost_per_share: self.est_cost_per_share,
            outcome,
            invalidation: self.invalidation,
            evidence: self.evidence,
            status: PlanStatus::Proposed,
            shadow_reason: None,
        }
    }
}

/// A strategy's answer for one symbol at one scan.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub enum Proposal {
    /// A conditional plan.
    Plan(PlanDraft),
    /// The setup was forming and something specific stopped it; recorded.
    Abstain(AbstainCode, Vec<Evidence>),
    /// Not applicable (wrong bucket or time, no setup forming); not recorded.
    Skip,
}

/// A strategy: a pure function from evidence to a conditional plan or an abstention (docs/08 §1).
pub trait Strategy: Send + Sync {
    /// Stable id, e.g. `"orb_long"`.
    fn id(&self) -> &'static str;
    /// Version; increases whenever the logic or the defaults change. Stamped on every plan.
    fn version(&self) -> u32;
    /// Buckets in which the strategy may propose.
    fn buckets(&self) -> &'static [BucketId];
    /// Propose a plan, abstain or skip.
    fn propose(&self, ctx: &StrategyContext<'_>) -> Proposal;
    /// For an open position, at a 5-minute close: the invalidation code when the thesis no longer holds.
    fn invalidated(&self, ctx: &StrategyContext<'_>, plan: &TradePlan) -> Option<String>;
    /// The strategy reference stamped on plans and abstentions.
    fn reference(&self) -> StrategyRef {
        StrategyRef {
            id: self.id().to_string(),
            version: self.version(),
        }
    }
}
