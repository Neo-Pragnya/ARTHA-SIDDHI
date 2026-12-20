//! `SyntheticMarket`: the Phase 1 [`MarketProvider`] (docs/05).
//!
//! Days are generated strictly in order because price, volatility and episode state carry from one
//! day to the next. The regime chain and the benchmark start `regime_history_days` sessions before
//! the first trading session; the rest of the universe joins `warmup_days` sessions before it.
//!
//! Session events, in kernel tie order: catalyst items published the previous evening (their `ts`
//! falls before the session opens), `SessionOpen` at the first generated minute (07:00 ET with the
//! pre-market, else 09:30), halt changes, one `MinuteClose` per minute (`ts` = bar close) and
//! `SessionClose` at the regular close. There are no post-market bars.

use crate::day::{DayContext, DayResult, Generator};
use crate::faults;
use crate::provider::{MarketProvider, SessionData, WarmupData, WarmupSink};
use crate::regime::{Chain, MarketState};
use crate::scripts::ScriptPlan;
use crate::seasonal::DayShape;
use crate::skeleton::SymbolState;
use crate::tables::{catalyst, regime as regime_table};
use crate::universe::{self, MAX_UNIVERSE};
use artha_core::CoreError;
use artha_core::calendar::{Calendar, SessionBounds, et_instant};
use artha_core::config::MarketConfig;
use artha_core::events::InputEvent;
use artha_core::market::{Bar, CatalystItem, Universe};
use artha_core::time::{DAY_MS, MINUTE_MS, TradingDay, Ts};
use artha_core::truth::TruthSession;

/// Calendar facts of one generated day.
#[derive(Debug, Clone, Copy, PartialEq)]
struct DayInfo {
    day: TradingDay,
    prev: TradingDay,
    bounds: SessionBounds,
    key: u64,
    offset: i64,
}

/// Stream key of a day: whole days from the Unix epoch to its noon (ET), as an unsigned number.
pub fn day_key(d: TradingDay) -> u64 {
    (et_instant(d, 12, 0).millis().div_euclid(DAY_MS)).cast_unsigned()
}

/// The synthetic market: a seeded generator of sessions with truth labels.
pub struct SyntheticMarket {
    cfg: MarketConfig,
    seed: u64,
    universe: Universe,
    gen_: Generator,
    days: Vec<DayInfo>,
    universe_start: usize,
    first_session: usize,
    next_idx: usize,
    splice_idx: Option<usize>,
    market_state: MarketState,
    states: Vec<SymbolState>,
    shapes: Vec<(u16, DayShape)>,
    warm_done: bool,
    truth_enabled: bool,
    first_day: TradingDay,
    burn_in: u32,
}

impl std::fmt::Debug for SyntheticMarket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SyntheticMarket")
            .field("seed", &self.seed)
            .field("symbols", &self.universe.len())
            .field("days", &self.days.len())
            .field("next_idx", &self.next_idx)
            .finish_non_exhaustive()
    }
}

fn check(cfg: &MarketConfig) -> Result<(), CoreError> {
    let bad = |m: String| Err(CoreError::InvalidConfig(m));
    if cfg.version != 1 {
        return bad(format!(
            "market.version {} is not supported (expected 1)",
            cfg.version
        ));
    }
    if cfg.universe_size == 0 || cfg.universe_size > MAX_UNIVERSE {
        return bad(format!(
            "market.universe_size {} outside 1..={MAX_UNIVERSE}",
            cfg.universe_size
        ));
    }
    let max_speed = regime_table::max_speed();
    if !(cfg.regime_speed > 0.0 && cfg.regime_speed <= max_speed) {
        return bad(format!(
            "market.regime_speed {} outside (0, {max_speed:.3}]",
            cfg.regime_speed
        ));
    }
    if !(0.0..=2.0).contains(&cfg.drift_scale) {
        return bad(format!("market.drift_scale {} outside [0, 2]", cfg.drift_scale));
    }
    if !(0.0..=1.0).contains(&cfg.catalyst_rate) {
        return bad(format!(
            "market.catalyst_rate {} outside [0, 1]",
            cfg.catalyst_rate
        ));
    }
    if cfg.intraday_history_days > cfg.warmup_days {
        return bad("market.intraday_history_days exceeds market.warmup_days".into());
    }
    Ok(())
}

impl SyntheticMarket {
    /// A market from `cfg` and `seed` whose first trading session is `start_day` (or the next trading
    /// day after it) and which yields `sessions` sessions.
    pub fn new(
        cfg: &MarketConfig,
        seed: u64,
        start_day: TradingDay,
        sessions: u32,
        cal: &dyn Calendar,
    ) -> Result<Self, CoreError> {
        Self::with_burn_in(cfg, seed, start_day, 0, sessions, cal)
    }

    /// A market that first yields `burn_in` sessions on the trading days before `start_day` (or the
    /// next trading day after it), then `sessions` sessions from it. Warm-up history ends before the
    /// first burn-in day; script `day_offset` 0 is still `start_day` (burn-in days have negative offsets).
    pub fn with_burn_in(
        cfg: &MarketConfig,
        seed: u64,
        start_day: TradingDay,
        burn_in: u32,
        sessions: u32,
        cal: &dyn Calendar,
    ) -> Result<Self, CoreError> {
        check(cfg)?;
        let (universe, params) = universe::build(seed, cfg.universe_size);
        let scripts = ScriptPlan::new(&cfg.scripts, &universe)?;
        let reported = if cal.is_trading_day(start_day) {
            start_day
        } else {
            cal.next_trading_day(start_day)
        };
        let mut first = reported;
        for _ in 0..burn_in {
            first = cal.prev_trading_day(first);
        }
        let sessions = sessions + burn_in;
        let history = cfg.regime_history_days.max(cfg.warmup_days) as usize;
        let mut back = Vec::with_capacity(history);
        let mut d = first;
        for _ in 0..history {
            d = cal.prev_trading_day(d);
            back.push(d);
        }
        back.reverse();
        let mut list = back;
        let mut d = first;
        for i in 0..sessions {
            if i > 0 {
                d = cal.next_trading_day(d);
            }
            list.push(d);
        }
        let days: Vec<DayInfo> = list
            .iter()
            .enumerate()
            .map(|(i, &day)| DayInfo {
                day,
                prev: cal.prev_trading_day(day),
                bounds: cal.session_bounds(day),
                key: day_key(day),
                offset: i as i64 - history as i64 - i64::from(burn_in),
            })
            .collect();
        let splice_idx = match cfg.future_splice {
            Some(s) => {
                if !cal.is_trading_day(s.day) {
                    return Err(CoreError::InvalidConfig(format!(
                        "future_splice.day {} is not a trading day",
                        s.day
                    )));
                }
                let idx = days.iter().position(|x| x.day == s.day);
                if let Some(i) = idx
                    && s.minute >= days[i].bounds.regular_minutes()
                {
                    return Err(CoreError::InvalidConfig(format!(
                        "future_splice.minute {} is after the close",
                        s.minute
                    )));
                }
                idx
            }
            None => None,
        };
        let mut shapes = Vec::new();
        for info in &days {
            let nr = info.bounds.regular_minutes();
            if !shapes.iter().any(|(k, _)| *k == nr) {
                shapes.push((nr, DayShape::new(usize::from(nr), cfg.premarket)));
            }
        }
        let states = params.iter().map(SymbolState::initial).collect();
        let chain = Chain::new(cfg.regime_speed, cfg.initial_regime);
        let mut gen_ = Generator::new(params, scripts, chain, seed, cfg.catalyst_rate, cfg.halts);
        gen_.drift_scale = cfg.drift_scale;
        Ok(Self {
            cfg: cfg.clone(),
            seed,
            universe,
            gen_,
            days,
            universe_start: history - cfg.warmup_days as usize,
            first_session: history,
            next_idx: 0,
            splice_idx,
            market_state: MarketState { regime: None, h: 0.0 },
            states,
            shapes,
            warm_done: false,
            truth_enabled: true,
            first_day: first,
            burn_in,
        })
    }

    /// Turns truth labels on or off (off: `TruthSession.symbols` is empty). Events do not change.
    pub fn set_truth_enabled(&mut self, on: bool) {
        self.truth_enabled = on;
    }

    /// The base seed.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Burn-in sessions yielded before the first reported session.
    pub fn burn_in_sessions(&self) -> u32 {
        self.burn_in
    }

    /// The trading days of the sessions this market yields (burn-in first).
    pub fn session_days(&self) -> Vec<TradingDay> {
        self.days[self.first_session..].iter().map(|d| d.day).collect()
    }

    /// The warm-up streamed (docs/02 §10, WP-44): like [`MarketProvider::warmup`], but each warm-up
    /// session's minute rows are handed to `on_session` (one `Vec<Bar>` per symbol, universe order,
    /// oldest session first) as soon as they are generated and are dropped before the next session is
    /// generated. The returned `minute` holds an empty list per symbol; everything else is as
    /// `warmup` returns it. Only the last `intraday_history_days` sessions have rows. A second call,
    /// or a call after `next_session`, hands nothing to `on_session` and returns empty history.
    pub fn warmup_streamed(&mut self, on_session: &mut WarmupSink<'_>) -> WarmupData {
        if self.warm_done {
            return self.empty_warmup();
        }
        self.warm_done = true;
        self.run_warmup(Some(on_session))
    }

    fn empty_warmup(&self) -> WarmupData {
        WarmupData {
            daily: Vec::new(),
            daily_rv: Vec::new(),
            minute: Vec::new(),
            benchmark_history: Vec::new(),
            first_day: self.first_day,
        }
    }

    fn gen_day(&mut self, idx: usize, keep_rows: bool, want_truth: bool) -> (DayInfo, u64, Ts, DayResult) {
        let info = self.days[idx];
        let (seed, splice) = match (self.cfg.future_splice, self.splice_idx) {
            (Some(s), Some(si)) if idx > si => (s.seed, None),
            (Some(s), Some(si)) if idx == si => (self.seed, Some((s.seed, s.minute))),
            _ => (self.seed, None),
        };
        let n_active = if idx >= self.universe_start {
            self.universe.len()
        } else {
            1
        };
        let first_ts = if self.cfg.premarket {
            info.bounds.pre_open
        } else {
            info.bounds.open
        };
        let nr = info.bounds.regular_minutes();
        let shape_pos = self.shapes.iter().position(|(k, _)| *k == nr).unwrap_or(0);
        let ctx = DayContext {
            day: info.day,
            seed,
            splice,
            key: info.key,
            offset: info.offset,
            shape: &self.shapes[shape_pos].1,
            first_ts,
            n_active,
            keep_rows,
            want_truth,
        };
        let res = self.gen_.day(&ctx, &mut self.market_state, &mut self.states);
        (info, seed, first_ts, res)
    }

    fn catalyst_items(&self, info: &DayInfo, res: &DayResult) -> Vec<CatalystItem> {
        res.catalysts
            .iter()
            .map(|(sym, c)| {
                let (day, minute) = if c.evening {
                    (info.prev, c.minute_et)
                } else {
                    (info.day, c.minute_et)
                };
                let name = &self.universe.symbols[*sym as usize].name;
                let template = catalyst::headlines(c.kind, c.sentiment >= 0.0)[c.headline];
                CatalystItem {
                    id: catalyst_id(info.key, *sym),
                    symbol: artha_core::ids::SymbolId(*sym),
                    ts: et_instant(day, minute / 60, minute % 60),
                    kind: c.kind,
                    headline: template.replace("{name}", name),
                    credibility: c.credibility,
                    sentiment: c.sentiment,
                }
            })
            .collect()
    }

    /// Generates the warm-up. With a `sink`, each session's minute rows (one `Vec<Bar>` per symbol,
    /// in universe order) are handed to it as soon as the session is generated and then dropped, so
    /// the returned `minute` is empty per symbol; without one they are kept in `minute`.
    fn run_warmup(&mut self, mut sink: Option<&mut WarmupSink<'_>>) -> WarmupData {
        let n_sym = self.universe.len();
        let wd = self.cfg.warmup_days as usize;
        let ih = self.cfg.intraday_history_days as usize;
        let rh = self.cfg.regime_history_days as usize;
        let mut daily = vec![Vec::with_capacity(wd); n_sym];
        let mut daily_rv = vec![Vec::with_capacity(wd); n_sym];
        let keep = if sink.is_some() { 0 } else { ih };
        let mut minute: Vec<Vec<Vec<Bar>>> = vec![Vec::with_capacity(keep); n_sym];
        let mut bench = Vec::with_capacity(rh);
        let bench_from = self.first_session - rh;
        let rows_from = self.first_session - ih;
        while self.next_idx < self.first_session {
            let idx = self.next_idx;
            let (_, _, _, mut res) = self.gen_day(idx, idx >= rows_from, false);
            self.next_idx += 1;
            if idx >= bench_from {
                bench.push((res.stats[0].daily, res.stats[0].rv));
            }
            if idx >= self.universe_start {
                for (s, st) in res.stats.iter().enumerate() {
                    daily[s].push(st.daily);
                    daily_rv[s].push(st.rv);
                }
                if let Some(f) = sink.as_mut() {
                    if !res.rows.is_empty() {
                        f(&res.rows);
                    }
                } else {
                    for (s, row) in res.rows.drain(..).enumerate() {
                        minute[s].push(row);
                    }
                }
            }
        }
        WarmupData {
            daily,
            daily_rv,
            minute,
            benchmark_history: bench,
            first_day: self.first_day,
        }
    }
}

/// Catalyst item id: unique per symbol-day (`day key × 100 000 + symbol + 1`).
pub fn catalyst_id(day_key: u64, sym: u32) -> u64 {
    day_key * 100_000 + u64::from(sym) + 1
}

impl MarketProvider for SyntheticMarket {
    fn universe(&self) -> &Universe {
        &self.universe
    }

    /// Generates the warm-up history on the first call. It is not kept: later calls (and a call
    /// after `next_session`, which runs the warm-up itself) return empty history with `first_day`.
    fn warmup(&mut self) -> WarmupData {
        if self.warm_done {
            return self.empty_warmup();
        }
        self.warm_done = true;
        self.run_warmup(None)
    }

    fn next_session(&mut self) -> Option<SessionData> {
        if !self.warm_done {
            self.warm_done = true;
            self.run_warmup(Some(&mut |_| {}));
        }
        if self.next_idx >= self.days.len() {
            return None;
        }
        let idx = self.next_idx;
        let want_truth = self.truth_enabled;
        let (info, seed, first_ts, mut res) = self.gen_day(idx, false, want_truth);
        self.next_idx += 1;
        let items = self.catalyst_items(&info, &res);
        let n = res.minute_bars.len();
        let mut events = Vec::with_capacity(n + items.len() + res.halts.len() + 2);
        events.push(InputEvent::SessionOpen {
            day: info.day,
            ts: first_ts,
        });
        for halt in res.halts.drain(..) {
            events.push(InputEvent::HaltChange { halt });
        }
        if want_truth {
            for it in &items {
                if let Some(t) = res.truth.get_mut(it.symbol.index()) {
                    t.catalyst = Some(it.id);
                }
            }
        }
        for item in items {
            events.push(InputEvent::Catalyst { item });
        }
        let rate = self.gen_.scripts.fault_rate();
        // `stale` scripts (WP-46): the symbol's bars and quotes are not delivered in the window.
        let n_pre = if self.cfg.premarket {
            usize::try_from(info.bounds.open.ms_since(info.bounds.pre_open) / MINUTE_MS).unwrap_or(0)
        } else {
            0
        };
        for (sym, from, n) in self.gen_.scripts.day.stale(info.offset) {
            let a = (n_pre + usize::from(from)).min(res.minute_bars.len());
            let b = (a + usize::from(n)).min(res.minute_bars.len());
            let id = artha_core::ids::SymbolId(sym);
            for t in a..b {
                res.minute_bars[t].retain(|(s, _)| *s != id);
                res.minute_quotes[t].retain(|(s, _)| *s != id);
            }
        }
        let quotes = std::mem::take(&mut res.minute_quotes);
        for (t, (mut bars, quotes)) in std::mem::take(&mut res.minute_bars)
            .into_iter()
            .zip(quotes)
            .enumerate()
        {
            if let Some(r) = rate {
                faults::apply(seed, info.key, t, r, &mut bars);
            }
            let ts = first_ts.plus_ms((t as i64 + 1) * MINUTE_MS);
            events.push(InputEvent::MinuteClose { ts, bars, quotes });
        }
        events.push(InputEvent::SessionClose {
            day: info.day,
            ts: info.bounds.close,
        });
        events.sort_by_key(InputEvent::order_key);
        let truth = TruthSession {
            day: info.day,
            regime: res.market.regime,
            factor_day_type: res.market.day_type,
            symbols: std::mem::take(&mut res.truth),
        };
        Some(SessionData {
            day: info.day,
            events,
            truth,
        })
    }
}
