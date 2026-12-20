//! Evaluation types (docs/11 §6). Tuples of the specification are named structs here
//! (`AbstainCount`, `RiskCodeCount`, `StrategyBrier`, `StatusCount`, `PlansByDayType`, `GroupSet`);
//! see docs/plan/contract-changes.md.

use crate::money::Money;
use crate::plan::AbstainCode;
use crate::risk::RiskCode;
use crate::time::Ts;
use serde::{Deserialize, Serialize};

/// The sentence every synthetic-market result carries.
pub const SYNTHETIC_NOTICE: &str = "Results on a synthetic market are statements about the code and the generator, \
not about any real market. Nothing here is financial advice.";

/// The second sentence of every result of an `exercise` run (`strategies.min_edge_r < 0`).
pub const EXERCISE_NOTICE: &str = "Exercise run: the edge floor is negative and sizing is fixed-fraction, so this run \
tests the machinery (orders, fills, the ledger, settlement). Its results say nothing about any strategy.";

/// The sentence every result on the null market carries (`market.drift_scale == 0`, ADR 017).
pub const NULL_MARKET_NOTICE: &str = "Null market: every directional term of the generator is switched off, so no \
rule has an edge here. Any edge reported on this market comes from look-ahead, optimistic fills or a counting error.";

/// The notice of a result: [`SYNTHETIC_NOTICE`], followed by [`EXERCISE_NOTICE`] for an exercise run.
pub fn notice(exercise: bool) -> String {
    notice_for(exercise, false)
}

/// The notice of a result: [`SYNTHETIC_NOTICE`], then [`NULL_MARKET_NOTICE`] on the null market, then
/// [`EXERCISE_NOTICE`] for an exercise run.
pub fn notice_for(exercise: bool, null_market: bool) -> String {
    let mut s = SYNTHETIC_NOTICE.to_owned();
    if null_market {
        s.push(' ');
        s.push_str(NULL_MARKET_NOTICE);
    }
    if exercise {
        s.push(' ');
        s.push_str(EXERCISE_NOTICE);
    }
    s
}

/// A two-sided interval.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Interval {
    /// Lower end.
    pub lo: f64,
    /// Upper end.
    pub hi: f64,
}

/// Trade statistics over a group of trades ("all", or one value of a grouping key).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct GroupStats {
    /// "all", or the group's value.
    pub key: String,
    /// Trades.
    pub trades: u32,
    /// Trades with `net > 0`.
    pub wins: u32,
    /// Net result.
    pub net: Money,
    /// Gross result.
    pub gross: Money,
    /// Fees.
    pub fees: Money,
    /// `wins / trades`.
    pub win_rate: Option<f64>,
    /// Mean R.
    pub expectancy_r: Option<f64>,
    /// Session-bootstrap 90% interval of the expectancy.
    pub expectancy_ci: Option<Interval>,
    /// Mean R of winners.
    pub avg_win_r: Option<f64>,
    /// Mean R of losers.
    pub avg_loss_r: Option<f64>,
    /// `avg_win_r / |avg_loss_r|`.
    pub payoff: Option<f64>,
    /// `Σ net⁺ / |Σ net⁻|`.
    pub profit_factor: Option<f64>,
    /// Mean of the worst 5% of R.
    pub tail_r: Option<f64>,
    /// Median holding time, minutes.
    pub median_hold_min: Option<f64>,
    /// Mean entry slippage, basis points.
    pub slip_entry_bps: Option<f64>,
    /// Mean exit slippage, basis points.
    pub slip_exit_bps: Option<f64>,
    /// Share of entered plans that reached target (shadow resolution).
    pub target_rate: Option<f64>,
    /// Mean stated `p_target`.
    pub mean_p_target: Option<f64>,
}

impl GroupStats {
    /// A group with no trades.
    pub fn empty(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            trades: 0,
            wins: 0,
            net: Money::ZERO,
            gross: Money::ZERO,
            fees: Money::ZERO,
            win_rate: None,
            expectancy_r: None,
            expectancy_ci: None,
            avg_win_r: None,
            avg_loss_r: None,
            payoff: None,
            profit_factor: None,
            tail_r: None,
            median_hold_min: None,
            slip_entry_bps: None,
            slip_exit_bps: None,
            target_rate: None,
            mean_p_target: None,
        }
    }
}

/// Count of abstentions with one code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AbstainCount {
    /// Code.
    pub code: AbstainCode,
    /// Count.
    pub count: u32,
}

/// Count of risk rejections with one code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RiskCodeCount {
    /// Code.
    pub code: RiskCode,
    /// Count.
    pub count: u32,
}

/// Run evaluation up to `as_of` (also the end-of-session summary).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct EvalSummary {
    /// Time of the summary.
    pub as_of: Ts,
    /// True for every Phase 1 run.
    pub synthetic: bool,
    /// Sessions covered.
    pub sessions: u32,
    /// Starting equity.
    pub start_equity: Money,
    /// Current equity.
    pub equity: Money,
    /// `equity / start_equity − 1`.
    pub net_return: f64,
    /// Statistics over all trades.
    pub overall: GroupStats,
    /// Maximum drawdown of session-close equity.
    pub max_drawdown: f64,
    /// Maximum drawdown of the 5-minute equity series.
    pub max_drawdown_intraday: f64,
    /// Annualised Sharpe of daily returns.
    pub sharpe: Option<f64>,
    /// Annualised Sortino of daily returns.
    pub sortino: Option<f64>,
    /// Probabilistic Sharpe ratio against 0.
    pub psr: Option<f64>,
    /// How the Sharpe was computed ("daily returns, D sessions, risk-free rate 0").
    pub sharpe_note: String,
    /// Mean gross exposure ÷ equity over session minutes.
    pub exposure: f64,
    /// `Σ buy notional / mean equity`.
    pub turnover: f64,
    /// Filled ÷ submitted entry quantity.
    pub fill_rate: Option<f64>,
    /// `Σ(spread + impact + fees) / Σ |gross|`.
    pub cost_share: Option<f64>,
    /// Plans proposed.
    pub plans_proposed: u32,
    /// Plans funded.
    pub plans_funded: u32,
    /// Plans entered.
    pub plans_entered: u32,
    /// Abstentions by code.
    pub abstentions: Vec<AbstainCount>,
    /// Risk rejections by code.
    pub rejections: Vec<RiskCodeCount>,
}

impl EvalSummary {
    /// A summary with no trades and no sessions.
    pub fn empty(as_of: Ts, start_equity: Money) -> Self {
        Self {
            as_of,
            synthetic: true,
            sessions: 0,
            start_equity,
            equity: start_equity,
            net_return: 0.0,
            overall: GroupStats::empty("all"),
            max_drawdown: 0.0,
            max_drawdown_intraday: 0.0,
            sharpe: None,
            sortino: None,
            psr: None,
            sharpe_note: "daily returns, 0 sessions, risk-free rate 0".into(),
            exposure: 0.0,
            turnover: 0.0,
            fill_rate: None,
            cost_share: None,
            plans_proposed: 0,
            plans_funded: 0,
            plans_entered: 0,
            abstentions: Vec::new(),
            rejections: Vec::new(),
        }
    }
}

mod compare;
mod report;
pub use compare::{ComparedMetric, Comparison, SeedValue};

pub use report::{
    BacktestReport, CalibrationReport, Confusion, EquityBandPoint, FirstConfident, FirstConfidentAt,
    GroupSet, PlansByDayType, ReliabilityBin, SeedResult, Spread, StatusCount, StrategyBrier, TimedScore,
    TruthReport,
};
