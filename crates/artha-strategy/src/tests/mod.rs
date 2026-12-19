//! Test fixtures: an owned bundle of everything a `StrategyContext` borrows, and one proposing
//! feature set per playbook.

mod playbooks;
mod properties;
mod registry;
mod rules;

use crate::context::StrategyContext;
use artha_core::prelude::*;
use artha_core::samples;

/// Day-type order of `DayTypePosterior::probs`.
pub(crate) const SPIKE: usize = 0;
pub(crate) const TREND_UP: usize = 1;
pub(crate) const PLUNGE: usize = 2;
pub(crate) const RANGE: usize = 4;

/// Everything a context borrows, owned.
#[derive(Debug, Clone)]
pub(crate) struct Fixture {
    pub symbol: SymbolInfo,
    pub features: FeatureSet,
    pub candidate: ScreenerCandidate,
    pub inference: InferenceResult,
    pub day_type: DayTypePosterior,
    pub session: SessionBounds,
    pub cost: ExecConfig,
    pub bucket: Option<BucketId>,
    pub minute: u16,
    pub has_position: bool,
    pub has_live_plan: bool,
    pub last_stop_out: Option<Ts>,
}

impl Fixture {
    /// A neutral fixture: eligible, warm, calm regime, sigma 2 %, uniform day types.
    pub(crate) fn base(bucket: BucketId, minute: u16) -> Self {
        let day = samples::day();
        let session = UsEquityCalendar.session_bounds(day);
        let mut features = FeatureSet::empty(SymbolId(1), session.open.plus_minutes(i64::from(minute)));
        features.quality.warm = true;
        features.daily.sessions = 120;
        features.daily.adv20 = Some(1.0e6);
        let i = &mut features.intraday;
        i.minute_of_session = Some(minute);
        i.spread_bps = Some(2.0);
        let mut candidate = samples::candidate();
        candidate.eligible = true;
        candidate.rejections.clear();
        candidate.rank = Some(1);
        let mut inference = samples::inference();
        inference.abstain = None;
        let mut day_type = samples::day_type_posterior();
        day_type.probs = [Prob::uncalibrated(0.2); 5];
        Self {
            symbol: samples::symbol_info(),
            features,
            candidate,
            inference,
            day_type,
            session,
            cost: ExecConfig::default(),
            bucket: Some(bucket),
            minute,
            has_position: false,
            has_live_plan: false,
            last_stop_out: None,
        }
    }

    /// Sets one day-type probability.
    pub(crate) fn p(&mut self, idx: usize, p: f64) -> &mut Self {
        self.day_type.probs[idx] = Prob::uncalibrated(p);
        self
    }

    /// The scan time.
    pub(crate) fn as_of(&self) -> Ts {
        self.session.open.plus_minutes(i64::from(self.minute))
    }

    /// The context over this fixture (flat by 15:50 ET, i.e. ten minutes before a full-day close).
    pub(crate) fn ctx(&self) -> StrategyContext<'_> {
        StrategyContext {
            as_of: self.as_of(),
            day: samples::day(),
            bucket: self.bucket,
            minute_of_session: self.minute,
            symbol: &self.symbol,
            features: &self.features,
            candidate: &self.candidate,
            inference: &self.inference,
            day_type: &self.day_type,
            session: &self.session,
            cost: &self.cost,
            flat_by: self.session.close.plus_minutes(-10),
            qty_hint: 500.0,
            has_position: self.has_position,
            has_live_plan: self.has_live_plan,
            last_stop_out: self.last_stop_out,
        }
    }
}

/// `orb_long` proposing at 09:50.
pub(crate) fn orb() -> Fixture {
    let mut f = Fixture::base(BucketId::Open, 20);
    let i = &mut f.features.intraday;
    i.last = Some(50.10);
    i.or_high = Some(50.0);
    i.or_low = Some(49.0);
    i.atr_5m = Some(0.5);
    i.rvol_tod = Some(2.0);
    i.vwap = Some(49.8);
    i.gap_pct = Some(0.01);
    f.p(TREND_UP, 0.5).p(SPIKE, 0.1);
    f
}

/// `vwap_pullback_long` proposing at 11:00.
pub(crate) fn vwap_pullback() -> Fixture {
    let mut f = Fixture::base(BucketId::LateMorning, 90);
    let i = &mut f.features.intraday;
    i.last = Some(51.0);
    i.vwap = Some(50.8);
    i.atr_5m = Some(0.5);
    i.ret_open = Some(0.025);
    i.above_vwap_frac = Some(0.8);
    i.higher_lows = Some(2.0);
    i.vwap_dist_atr = Some(0.4);
    i.pullback_depth = Some(0.4);
    i.ret_5m = Some(0.001);
    i.last_pivot_low = Some(50.7);
    i.day_high = Some(52.0);
    f.p(TREND_UP, 0.5);
    f
}

/// `plunge_reclaim_long` proposing at 10:45.
pub(crate) fn plunge_reclaim() -> Fixture {
    let mut f = Fixture::base(BucketId::LateMorning, 75);
    let i = &mut f.features.intraday;
    i.session_open = Some(50.0);
    i.day_low = Some(48.5);
    i.lod_age_min = Some(30.0);
    i.higher_lows = Some(1.0);
    i.vwap_dist_atr = Some(0.3);
    i.vwap_cross_count = Some(2.0);
    i.high_30m = Some(49.6);
    i.last = Some(49.5);
    i.last_pivot_low = Some(49.0);
    i.atr_5m = Some(0.5);
    f.p(PLUNGE, 0.5);
    f
}

/// `range_revert_long` proposing at 12:00.
pub(crate) fn range_revert() -> Fixture {
    let mut f = Fixture::base(BucketId::Midday, 150);
    let i = &mut f.features.intraday;
    i.range_pos = Some(0.15);
    i.adx_5m = Some(15.0);
    i.last = Some(49.0);
    i.vwap = Some(49.6);
    i.day_low = Some(48.8);
    i.atr_5m = Some(0.4);
    f.p(RANGE, 0.6);
    f
}

/// `range_break_long` proposing at 14:10.
pub(crate) fn range_break() -> Fixture {
    let mut f = Fixture::base(BucketId::Afternoon, 280);
    let i = &mut f.features.intraday;
    i.ret_open = Some(0.015);
    i.last = Some(50.9);
    i.vwap = Some(50.5);
    i.range_30m_atr = Some(1.5);
    i.high_30m = Some(51.0);
    i.low_30m = Some(50.4);
    i.atr_5m = Some(0.4);
    f.p(TREND_UP, 0.5);
    f
}

/// `power_hour_long` proposing at 15:10.
pub(crate) fn power_hour() -> Fixture {
    let mut f = Fixture::base(BucketId::PowerHour, 340);
    let i = &mut f.features.intraday;
    i.ret_open = Some(0.025);
    i.efficiency_30m = Some(0.5);
    i.range_pos = Some(0.85);
    i.rvol_tod = Some(1.2);
    i.last = Some(52.0);
    i.vwap = Some(51.2);
    i.atr_5m = Some(0.4);
    f.p(TREND_UP, 0.6);
    f
}

/// The default registry's strategy with this id.
pub(crate) fn strategy(id: &str) -> Box<dyn crate::Strategy> {
    let cfg = StrategiesConfig::default();
    let sc = cfg.get(id).expect("default strategy");
    crate::playbooks::build(id, &sc.params).expect("builds")
}
