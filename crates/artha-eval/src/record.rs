//! `InferenceRecord`: what inference said each session, collected by the engine for the truth report.
//!
//! The engine fills one `SessionInference` per session after it closes: the filtered regime at the
//! close, and per symbol the day-type posterior at the four checkpoints, the episode probabilities, the
//! `sigma_day` forecast made at the open and the retrospective end-of-day label. It also adds one
//! `PlanOutcome` per proposed plan once its shadow resolution is known. Nothing here is read by the
//! kernel; truth labels are joined only in `truth_report`.

use artha_core::ids::SymbolId;
use artha_core::inference::{DayTypePosterior, PatternHypothesis, PatternKind};
use artha_core::plan::TradePlan;
use artha_core::time::TradingDay;
use artha_core::trade::{PlanResolution, ShadowOutcome};
use serde::{Deserialize, Serialize};

/// ET clock time at which the day-type posterior is scored (docs/11 §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Checkpoint {
    /// 10:00 ET.
    #[serde(rename = "10:00")]
    T1000,
    /// 11:00 ET.
    #[serde(rename = "11:00")]
    T1100,
    /// 13:00 ET.
    #[serde(rename = "13:00")]
    T1300,
    /// 15:00 ET.
    #[serde(rename = "15:00")]
    T1500,
}

impl Checkpoint {
    /// The four checkpoints in clock order.
    pub const ALL: [Checkpoint; 4] = [
        Checkpoint::T1000,
        Checkpoint::T1100,
        Checkpoint::T1300,
        Checkpoint::T1500,
    ];

    /// Label used in `TimedScore::at`, e.g. `"10:00"`.
    pub fn label(self) -> &'static str {
        match self {
            Checkpoint::T1000 => "10:00",
            Checkpoint::T1100 => "11:00",
            Checkpoint::T1300 => "13:00",
            Checkpoint::T1500 => "15:00",
        }
    }

    /// ET wall-clock `(hour, minute)` of the checkpoint.
    pub fn hour_minute(self) -> (u32, u32) {
        match self {
            Checkpoint::T1000 => (10, 0),
            Checkpoint::T1100 => (11, 0),
            Checkpoint::T1300 => (13, 0),
            Checkpoint::T1500 => (15, 0),
        }
    }

    /// Position in `ALL`.
    pub fn index(self) -> usize {
        self as usize
    }
}

/// Day-type probabilities at one checkpoint, in `PatternKind::INTRADAY` order.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DayTypeSnapshot {
    /// Checkpoint.
    pub at: Checkpoint,
    /// Probabilities of SpikeFade, TrendUp, PlungeRecover, TrendDown, Range.
    pub probs: [f64; 5],
}

impl DayTypeSnapshot {
    /// Snapshot of the calibrated probabilities (`Prob::p`) of a posterior.
    pub fn from_posterior(at: Checkpoint, posterior: &DayTypePosterior) -> Self {
        Self {
            at,
            probs: posterior.probs.map(|p| p.p),
        }
    }
}

/// Episode probabilities in `PatternKind::MULTIDAY` order from a list of hypotheses (missing kinds are 0).
pub fn episode_probs(hypotheses: &[PatternHypothesis]) -> [f64; 6] {
    let mut out = [0.0; 6];
    for h in hypotheses {
        if let Some(i) = PatternKind::MULTIDAY.iter().position(|k| *k == h.kind) {
            out[i] = h.prob.p;
        }
    }
    out
}

/// What inference said about one symbol on one session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SymbolInference {
    /// Symbol.
    pub symbol: SymbolId,
    /// Day-type posterior at the checkpoints reached (none for a symbol not scored that day).
    pub day_type: Vec<DayTypeSnapshot>,
    /// Episode probabilities in `PatternKind::MULTIDAY` order, at the close.
    pub episode: Option<[f64; 6]>,
    /// Forecast `sigma_day` made at the open (fraction, open-to-close log return).
    pub sigma_day: Option<f64>,
    /// Retrospective end-of-day day-type label (docs/07 §4.4).
    pub label: Option<PatternKind>,
}

impl SymbolInference {
    /// A symbol with nothing recorded yet.
    pub fn new(symbol: SymbolId) -> Self {
        Self {
            symbol,
            day_type: Vec::new(),
            episode: None,
            sigma_day: None,
            label: None,
        }
    }
}

/// What inference said on one session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionInference {
    /// Session.
    pub day: TradingDay,
    /// Filtered regime probabilities at the close, in `RegimeState::ALL` order (`None` while not warm).
    pub regime: Option<[f64; 4]>,
    /// Per symbol.
    pub symbols: Vec<SymbolInference>,
}

/// A proposed plan's shadow result, attributed to its session and symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanOutcome {
    /// Session the plan was proposed on.
    pub day: TradingDay,
    /// Symbol.
    pub symbol: SymbolId,
    /// Strategy id.
    pub strategy: String,
    /// True when the shadow resolution entered.
    pub entered: bool,
    /// True when it reached the first target.
    pub target: bool,
    /// Shadow result in R (0 when not entered).
    pub r: f64,
}

impl PlanOutcome {
    /// From a plan, its shadow resolution and the session it was proposed on.
    pub fn new(plan: &TradePlan, res: &PlanResolution, day: TradingDay) -> Self {
        Self {
            day,
            symbol: plan.symbol,
            strategy: plan.strategy.id.clone(),
            entered: res.outcome != ShadowOutcome::NotEntered,
            target: res.outcome == ShadowOutcome::Target,
            r: res.r,
        }
    }
}

/// Everything inference said during a run, per session, plus the plans' shadow results.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct InferenceRecord {
    /// One entry per session, any order (matched to truth by day).
    pub sessions: Vec<SessionInference>,
    /// One entry per proposed plan.
    pub plans: Vec<PlanOutcome>,
}
