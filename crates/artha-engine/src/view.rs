//! `KernelView`: read-only queries on the kernel for API snapshots and tests.

use crate::kernel::Kernel;
use artha_core::eval::EvalSummary;
use artha_core::features::FeatureSet;
use artha_core::ids::SymbolId;
use artha_core::inference::{DayTypePosterior, InferenceResult, MarketRegime};
use artha_core::ledger::{KillState, PortfolioSnapshot, Position};
use artha_core::market::{Bar, Universe};
use artha_core::money::Money;
use artha_core::order::Order;
use artha_core::plan::TradePlan;
use artha_core::run::{RunConfig, RunStatus};
use artha_core::screener::ScreenerCandidate;
use artha_core::time::{BucketId, Timeframe, TradingDay, Ts};
use artha_core::trade::{PlanResolution, Trade};
use artha_eval::{InferenceRecord, RunCounts};
use artha_exec::Broker;
use siddhi_features::{IndicatorSeries, IndicatorSet};

/// A borrowed, read-only view of the kernel's state.
#[derive(Debug, Clone, Copy)]
pub struct KernelView<'a> {
    k: &'a Kernel,
}

impl<'a> KernelView<'a> {
    pub(crate) fn new(k: &'a Kernel) -> Self {
        Self { k }
    }

    /// The run configuration.
    pub fn config(&self) -> &'a RunConfig {
        &self.k.inputs.cfg
    }

    /// The universe.
    pub fn universe(&self) -> &'a Universe {
        &self.k.inputs.universe
    }

    /// Time of the last input event stepped.
    pub fn clock(&self) -> Option<Ts> {
        self.k.clock.now
    }

    /// The session in progress (or the last one).
    pub fn day(&self) -> Option<TradingDay> {
        self.k.clock.day
    }

    /// True between `SessionOpen` and `SessionClose`.
    pub fn in_session(&self) -> bool {
        self.k.clock.in_session
    }

    /// True while burn-in sessions are being stepped (docs/11 §8).
    pub fn in_burn_in(&self) -> bool {
        self.k.in_burn_in()
    }

    /// Reported sessions closed so far (burn-in sessions are not counted).
    pub fn sessions_done(&self) -> u32 {
        self.k.clock.sessions_done - self.k.burn_in.closed
    }

    /// The current bucket.
    pub fn bucket(&self) -> Option<BucketId> {
        self.k.clock.bucket
    }

    /// Time of the latest focused scan.
    pub fn last_scan(&self) -> Option<Ts> {
        self.k.scan.last_scan
    }

    /// `Running`, or `Halted` after an invariant failure.
    pub fn status(&self) -> RunStatus {
        self.k.status
    }

    /// Invariant failures detected so far (debug builds check after every step).
    pub fn invariant_failures(&self) -> &'a [String] {
        &self.k.book.invariant_failures
    }

    /// Sequence number of the last output event (0 before the first).
    pub fn last_seq(&self) -> u64 {
        self.k.emit.last_seq()
    }

    /// Current features of a symbol.
    pub fn features(&self, s: SymbolId) -> Option<&'a FeatureSet> {
        self.k
            .models
            .features
            .get(s.index())
            .map(siddhi_features::SymbolState::features)
    }

    /// Retained completed bars of a symbol, oldest first.
    pub fn bars(&self, s: SymbolId, tf: Timeframe) -> &'a [Bar] {
        self.k.models.features.get(s.index()).map_or(&[], |f| f.bars(tf))
    }

    /// Indicator series aligned to `bars(s, tf)`.
    pub fn indicator_series(&self, s: SymbolId, tf: Timeframe, set: IndicatorSet) -> Option<IndicatorSeries> {
        self.k
            .models
            .features
            .get(s.index())
            .map(|f| f.indicator_series(tf, set))
    }

    /// The session's volatility forecast of a symbol, set at the open: the standard deviation of the
    /// day's open-to-close log return (a fraction), `None` before the first open or without a forecast.
    pub fn sigma_open(&self, s: SymbolId) -> Option<f64> {
        self.k.models.sigma_open.get(s.index()).copied().flatten()
    }

    /// The session's cumulative seasonal variance share `U_m` by minute of session (`U_0 = 0`), set at
    /// the open; empty before the first open. `rv_pace` at minute `m` is `Σ r² / (σ_open² · U_m)`.
    pub fn cum_share(&self) -> &'a [f64] {
        &self.k.models.cum_share
    }

    /// Latest inference of a symbol (from the latest scan that covered it).
    pub fn inference(&self, s: SymbolId) -> Option<&'a InferenceResult> {
        self.k.scan.inference.get(s.index()).and_then(Option::as_ref)
    }

    /// Latest day-type posterior of a symbol.
    pub fn day_type(&self, s: SymbolId) -> Option<&'a DayTypePosterior> {
        self.k.scan.posterior.get(s.index()).and_then(Option::as_ref)
    }

    /// Latest market regime: the nowcast of the latest scan, else the filtered regime at the close.
    pub fn regime(&self) -> &'a MarketRegime {
        self.k.scan.regime.as_ref().unwrap_or(&self.k.models.regime_close)
    }

    /// The latest scan's candidates.
    pub fn candidates(&self) -> &'a [ScreenerCandidate] {
        &self.k.scan.candidates
    }

    /// The portfolio now.
    pub fn portfolio(&self) -> PortfolioSnapshot {
        let ts = self.k.clock.now.unwrap_or(Ts::EPOCH);
        self.k.book.portfolio.snapshot(ts, self.k.book.gate.kill())
    }

    /// Open positions, by symbol.
    pub fn positions(&self) -> &'a [Position] {
        self.k.book.portfolio.positions().all()
    }

    /// Current equity.
    pub fn equity(&self) -> Money {
        self.k.book.portfolio.equity()
    }

    /// Working orders (`Held`, `New`, `PartiallyFilled`), by order id.
    pub fn working_orders(&self) -> &'a [Order] {
        self.k.book.broker.working()
    }

    /// Any order the broker has seen.
    pub fn order(&self, id: artha_core::ids::OrderId) -> Option<&'a Order> {
        self.k.book.broker.order(id)
    }

    /// Plans not yet in a terminal status, by plan id.
    pub fn live_plans(&self) -> impl Iterator<Item = &'a TradePlan> + 'a {
        self.k.book.plans.values().map(|r| &r.plan)
    }

    /// The kill switch.
    pub fn kill(&self) -> &'a KillState {
        self.k.book.gate.kill()
    }

    /// Closed trades.
    pub fn trades(&self) -> &'a [Trade] {
        &self.k.eval.trades
    }

    /// Session-close equity `E_1..E_D`.
    pub fn equity_daily(&self) -> &'a [(TradingDay, Money)] {
        &self.k.eval.equity_daily
    }

    /// Equity at each scan minute.
    pub fn equity_intraday(&self) -> &'a [(Ts, Money)] {
        &self.k.eval.equity_intraday
    }

    /// Every resolved plan with its shadow resolution.
    pub fn resolutions(&self) -> &'a [(TradePlan, PlanResolution)] {
        &self.k.eval.resolutions
    }

    /// What inference said each session (scored later against the generator by artha-eval).
    pub fn inference_record(&self) -> &'a InferenceRecord {
        &self.k.eval.record
    }

    /// Run counters.
    pub fn counts(&self) -> &'a RunCounts {
        &self.k.eval.counts
    }

    /// The latest session summary.
    pub fn summary(&self) -> Option<&'a EvalSummary> {
        self.k.eval.summary.as_ref()
    }
}
