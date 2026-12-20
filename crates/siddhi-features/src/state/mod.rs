//! `SymbolState`: one symbol's indicators, aggregators, volume profile and retained bars (docs/06 §5).

mod daily;
mod history;
mod intraday;

use crate::aggregator::Aggregator;
use crate::config::FeatureConfig;
use crate::indicator::Indicator;
use crate::series::{IndicatorSeries, IndicatorSet};
use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::features::{FeatureSet, IntradayFeatures};
use artha_core::market::{Bar, Quote, SymbolInfo};
use artha_core::time::{Session, Timeframe, TradingDay, Ts};
use daily::Daily;
use history::History;
use intraday::Intraday;

/// One-minute bars in a full trading day (pre-market 150, regular 390, post-market 240): the
/// retention buffers are reserved for this so `on_minute` does not allocate after warm-up.
const DAY_MINUTES: usize = 780;
/// Sessions of minute history required (with 60 daily sessions) for `quality.warm`.
pub const WARM_MINUTE_SESSIONS: u32 = 10;
/// Daily sessions required (with 10 minute sessions) for `quality.warm`.
pub const WARM_DAILY_SESSIONS: u32 = 60;

/// Feature state of one symbol. Feed it completed bars in time order; it never reads a bar in progress.
///
/// Call order per trading day: `on_session_open`, `set_vol_context` (optional; the open clears it),
/// `on_minute` for every one-minute bar (pre-market, regular, post-market), `on_session_close`.
#[derive(Debug, Clone)]
pub struct SymbolState {
    fs: FeatureSet,
    m1: History,
    m5: History,
    m15: History,
    d1: Vec<Bar>,
    agg5: Aggregator,
    agg15: Aggregator,
    agg_d: Aggregator,
    intra: Intraday,
    daily: Daily,
    minute_sessions: u32,
    regular_today: bool,
}

impl SymbolState {
    /// Fresh state for `info`.
    pub fn new(info: &SymbolInfo, cfg: &FeatureConfig) -> Self {
        let days = cfg.intraday_history_days.max(1) as usize;
        Self {
            fs: FeatureSet::empty(info.id, Ts::EPOCH),
            m1: History::new(days, DAY_MINUTES),
            m5: History::new(days, DAY_MINUTES / 5),
            m15: History::new(cfg.m15_history_days.max(1) as usize, DAY_MINUTES / 15),
            d1: Vec::with_capacity(512),
            agg5: Aggregator::new(Timeframe::M5),
            agg15: Aggregator::new(Timeframe::M15),
            agg_d: Aggregator::new(Timeframe::D1),
            intra: Intraday::new(cfg),
            daily: Daily::new(cfg, info.float_shares, info.is_benchmark),
            minute_sessions: 0,
            regular_today: false,
        }
    }

    /// Loads history: completed daily bars (oldest first), past sessions of one-minute bars (oldest
    /// first), and the benchmark's daily bars (matched by trading day; may be empty).
    ///
    /// The same as `warm_up_session` for each minute session, then `warm_up_daily`.
    pub fn warm_up(&mut self, daily: &[Bar], minute_sessions: &[Vec<Bar>], benchmark_daily: &[Bar]) {
        for session in minute_sessions {
            self.warm_up_session(session);
        }
        self.warm_up_daily(daily, benchmark_daily);
    }

    /// Streams one past session of one-minute bars into the warm-up (oldest session first; an
    /// empty session is skipped). The bars are not needed afterwards beyond this state's own
    /// retention. Replaying a session reads nothing of the daily state that survives the warm-up
    /// (only `intraday.prev_close`, which `warm_up_daily` clears), so the sessions may come before
    /// the daily bars: the result equals feeding the daily bars first (test
    /// `warm_up_order_does_not_matter`). Call `warm_up_daily` once after the last session.
    pub fn warm_up_session(&mut self, session: &[Bar]) {
        let Some(first) = session.first() else { return };
        self.on_session_open(UsEquityCalendar.trading_day_of(first.ts));
        for b in session {
            self.on_minute(b, None, None);
        }
        self.finish_intraday();
        self.agg_d.reset();
    }

    /// Completes the warm-up with the daily bars (oldest first) and the benchmark's daily bars
    /// (matched by trading day; may be empty), after every `warm_up_session`.
    pub fn warm_up_daily(&mut self, daily: &[Bar], benchmark_daily: &[Bar]) {
        let cal = UsEquityCalendar;
        let mut bench: Vec<(TradingDay, f64)> = Vec::with_capacity(benchmark_daily.len());
        for w in benchmark_daily.windows(2) {
            if w[0].is_valid() && w[1].is_valid() {
                bench.push((cal.trading_day_of(w[1].ts), (w[1].c / w[0].c).ln()));
            }
        }
        bench.sort_by_key(|p| p.0);
        for b in daily.iter().filter(|b| b.is_valid()) {
            let day = cal.trading_day_of(b.ts);
            let r = bench.binary_search_by_key(&day, |p| p.0).ok().map(|i| bench[i].1);
            self.daily.push(b, r, &mut self.fs.daily);
            self.d1.push(*b);
        }
        self.daily.write_rv(&mut self.fs.daily);
        if let Some(b) = daily.last() {
            self.fs.as_of = b.ts;
        }
        self.fs.intraday = IntradayFeatures::default();
        self.fs.quality.bars_missing_today = 0;
        self.fs.quality.stale = false;
        self.update_warm();
    }

    /// Starts trading day `day`: clears today's state; call before the day's first bar.
    pub fn on_session_open(&mut self, day: TradingDay) {
        let b = UsEquityCalendar.session_bounds(day);
        self.flush_leftovers();
        self.intra.reset_day(b.open, b.regular_minutes());
        self.m1.start_session();
        self.m5.start_session();
        self.m15.start_session();
        self.agg_d.reset();
        self.regular_today = false;
        self.fs.intraday = IntradayFeatures::default();
        self.fs.intraday.prev_close = self.daily.last_close();
        self.intra.five.write(&mut self.fs.intraday);
        self.fs.quality.bars_missing_today = 0;
        self.fs.quality.stale = false;
    }

    /// Sets the day's volatility context for `rv_pace`: `sigma_day` is the forecast session standard
    /// deviation at the open (fraction, not annualised) and `cum_share[t]` the cumulative seasonal
    /// share of session variance through minute `t` (docs/07 §2). Cleared at each open.
    pub fn set_vol_context(&mut self, sigma_day: f64, cum_share: &[f64]) {
        self.intra.set_vol_context(sigma_day, cum_share);
    }

    /// Marks the symbol halted or resumed (`quality.halted`).
    pub fn set_halted(&mut self, halted: bool) {
        self.fs.quality.halted = halted;
    }

    /// Feeds one completed one-minute bar. `min_of_session` overrides the minute computed from the
    /// day's open. Invalid bars are not fed and count in `quality.bars_missing_today`.
    pub fn on_minute(
        &mut self,
        bar: &Bar,
        quote: Option<&Quote>,
        min_of_session: Option<u16>,
    ) -> &FeatureSet {
        if let Some(q) = quote {
            self.fs.intraday.spread_bps = q.spread_bps();
        }
        if bar.validate().is_err() {
            self.fs.quality.bars_missing_today = self.fs.quality.bars_missing_today.saturating_add(1);
            self.fs.quality.stale = true;
            return &self.fs;
        }
        self.fs.quality.last_bar = bar.ts;
        self.fs.as_of = bar.ts.plus_minutes(1);
        self.m1.push(*bar);
        if let Some(e) = self.agg5.update(bar) {
            for b5 in e.iter() {
                self.on_5m(&b5);
            }
        }
        if let Some(e) = self.agg15.update(bar) {
            for b15 in e.iter() {
                self.m15.push(b15);
            }
        }
        match bar.session {
            Session::Regular => {
                self.agg_d.update(bar);
                let m = min_of_session.unwrap_or_else(|| self.intra.minute_of(bar.ts));
                if let Some(missing) = self.intra.on_regular(bar, m, &mut self.fs.intraday) {
                    self.regular_today = true;
                    let q = &mut self.fs.quality;
                    q.bars_missing_today = q.bars_missing_today.saturating_add(missing);
                    q.stale = missing > 0;
                }
            }
            Session::Pre => {
                self.intra.on_pre(bar, &mut self.fs.intraday);
                self.fs.quality.stale = false;
            }
            Session::Post | Session::Closed => self.fs.quality.stale = false,
        }
        &self.fs
    }

    /// Ends trading day `day`: completes the day's bars and updates the daily features.
    /// `benchmark_ret` is the benchmark's log return for the session (its `daily.ret_1d` after its
    /// own close); ignored for the benchmark itself, which uses its own return.
    pub fn on_session_close(&mut self, day: TradingDay, benchmark_ret: Option<f64>) -> &FeatureSet {
        let _ = day;
        if self.regular_today
            && let Some(lm) = self.intra.last_minute()
        {
            let trailing = self.intra.session_len().saturating_sub(lm + 1);
            let q = &mut self.fs.quality;
            q.bars_missing_today = q.bars_missing_today.saturating_add(trailing);
        }
        self.finish_intraday();
        if let Some(db) = self.agg_d.flush() {
            self.d1.push(db);
            self.daily.push(&db, benchmark_ret, &mut self.fs.daily);
        }
        self.daily.write_rv(&mut self.fs.daily);
        self.update_warm();
        &self.fs
    }

    /// Current features.
    pub fn features(&self) -> &FeatureSet {
        &self.fs
    }

    /// Retained completed bars of `tf`, oldest first.
    pub fn bars(&self, tf: Timeframe) -> &[Bar] {
        match tf {
            Timeframe::M1 => self.m1.as_slice(),
            Timeframe::M5 => self.m5.as_slice(),
            Timeframe::M15 => self.m15.as_slice(),
            Timeframe::D1 => &self.d1,
        }
    }

    /// Indicator series aligned to `bars(tf)`, for the chart API.
    pub fn indicator_series(&self, tf: Timeframe, set: IndicatorSet) -> IndicatorSeries {
        IndicatorSeries::compute(self.bars(tf), tf, set)
    }

    fn on_5m(&mut self, b: &Bar) {
        self.m5.push(*b);
        if b.session == Session::Regular {
            self.intra.on_5m(b, &mut self.fs.intraday);
        }
    }

    /// Completes the day's 5- and 15-minute buckets, the realised variance and the volume profile.
    fn finish_intraday(&mut self) {
        self.flush_leftovers();
        if self.regular_today {
            if let Some(rv) = self.intra.rv5.value() {
                self.daily.push_rv(rv);
            }
            self.minute_sessions += 1;
        }
        self.intra.rvol.end_session();
        self.regular_today = false;
    }

    fn flush_leftovers(&mut self) {
        if let Some(b5) = self.agg5.flush() {
            self.on_5m(&b5);
        }
        if let Some(b15) = self.agg15.flush() {
            self.m15.push(b15);
        }
    }

    fn update_warm(&mut self) {
        self.fs.daily.sessions = self.daily.sessions();
        self.fs.quality.warm =
            self.daily.sessions() >= WARM_DAILY_SESSIONS && self.minute_sessions >= WARM_MINUTE_SESSIONS;
    }
}

#[cfg(test)]
mod order_tests {
    use super::*;
    use crate::testutil::{Rng, daily_bar, day_bars, trading_days};
    use artha_core::samples;

    /// The warm-up as it was before WP-44: every daily bar first, then the minute sessions.
    fn daily_first(st: &mut SymbolState, daily: &[Bar], sessions: &[Vec<Bar>], bench: &[Bar]) {
        let cal = UsEquityCalendar;
        let mut br: Vec<(TradingDay, f64)> = bench
            .windows(2)
            .filter(|w| w[0].is_valid() && w[1].is_valid())
            .map(|w| (cal.trading_day_of(w[1].ts), (w[1].c / w[0].c).ln()))
            .collect();
        br.sort_by_key(|p| p.0);
        for b in daily.iter().filter(|b| b.is_valid()) {
            let day = cal.trading_day_of(b.ts);
            let r = br.binary_search_by_key(&day, |p| p.0).ok().map(|i| br[i].1);
            st.daily.push(b, r, &mut st.fs.daily);
            st.d1.push(*b);
        }
        for s in sessions {
            st.warm_up_session(s);
        }
        st.daily.write_rv(&mut st.fs.daily);
        if let Some(b) = daily.last() {
            st.fs.as_of = b.ts;
        }
        st.fs.intraday = IntradayFeatures::default();
        st.fs.quality.bars_missing_today = 0;
        st.fs.quality.stale = false;
        st.update_warm();
    }

    #[test]
    fn warm_up_order_does_not_matter() {
        let days = trading_days(TradingDay::from_ymd(2025, 2, 3).unwrap(), 90);
        let mut r = Rng::new(9);
        let mut prev = 30.0;
        let (n_daily, n_min) = (80, 22);
        let daily: Vec<Bar> = days[..n_daily]
            .iter()
            .map(|d| {
                let b = daily_bar(*d, prev, &mut r);
                prev = b.c;
                b
            })
            .collect();
        let sessions: Vec<Vec<Bar>> = days[n_daily - n_min..n_daily]
            .iter()
            .enumerate()
            .map(|(i, d)| day_bars(*d, 500 + i as u64, 30.0))
            .collect();
        let mut r2 = Rng::new(10);
        let mut prev2 = 400.0;
        let bench: Vec<Bar> = days[..n_daily]
            .iter()
            .map(|d| {
                let b = daily_bar(*d, prev2, &mut r2);
                prev2 = b.c;
                b
            })
            .collect();
        let info = samples::symbol_info();
        let cfg = FeatureConfig::default();
        let mut old = SymbolState::new(&info, &cfg);
        daily_first(&mut old, &daily, &sessions, &bench);
        let mut new = SymbolState::new(&info, &cfg);
        new.warm_up(&daily, &sessions, &bench);
        assert!(new.features().daily.beta60.is_some(), "the benchmark is matched");
        assert_eq!(old.features(), new.features());
        for tf in Timeframe::ALL {
            assert_eq!(old.bars(tf), new.bars(tf), "{tf:?}");
        }
        // And the first live session after the warm-up gives the same features minute by minute.
        let live = day_bars(days[n_daily], 999, 30.0);
        old.on_session_open(days[n_daily]);
        new.on_session_open(days[n_daily]);
        for b in &live {
            assert_eq!(old.on_minute(b, None, None), new.on_minute(b, None, None));
        }
        assert_eq!(
            old.on_session_close(days[n_daily], Some(0.001)),
            new.on_session_close(days[n_daily], Some(0.001))
        );
    }
}
