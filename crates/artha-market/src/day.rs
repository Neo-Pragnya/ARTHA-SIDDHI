//! One generated day for the active symbols: market level, factors, then each symbol independently
//! given the factor paths (skeleton → latent path → render). Handles the future splice.

use crate::factors::FactorPaths;
use crate::path::{self, MinuteLatent, PathInputs};
use crate::regime::{self, Chain, MarketDay, MarketState};
use crate::render::{self, RenderInputs, RenderStats};
use crate::scripted;
use crate::scripts::ScriptPlan;
use crate::seasonal::DayShape;
use crate::skeleton::{self, CatalystDraw, Skeleton, SymbolState};
use crate::universe::SymbolParams;
use artha_core::ids::SymbolId;
use artha_core::inference::PatternKind;
use artha_core::market::{Bar, Halt, Quote};
use artha_core::time::{Session, TradingDay, Ts};
use artha_core::truth::TruthSymbolDay;

/// Where and how one day is generated.
#[derive(Debug, Clone, Copy)]
pub struct DayContext<'a> {
    /// Calendar date.
    pub day: TradingDay,
    /// Seed of the day's streams.
    pub seed: u64,
    /// Future splice on this day: `(alternate seed, regular minute)`.
    pub splice: Option<(u64, u16)>,
    /// Stream key of the day.
    pub key: u64,
    /// Session offset from the first trading session.
    pub offset: i64,
    /// Intraday shapes.
    pub shape: &'a DayShape,
    /// Open time of the first generated minute.
    pub first_ts: Ts,
    /// Number of symbols simulated (ids `0..n_active`).
    pub n_active: usize,
    /// Keep each symbol's minute bars (warm-up history).
    pub keep_rows: bool,
    /// Build truth labels.
    pub want_truth: bool,
}

/// What one generated day produced.
#[derive(Debug, Clone, PartialEq)]
pub struct DayResult {
    /// The day's market level (the alternate one on a splice day).
    pub market: MarketDay,
    /// Bars per minute, sorted by `SymbolId`.
    pub minute_bars: Vec<Vec<(SymbolId, Bar)>>,
    /// Quotes per minute, sorted by `SymbolId` (halted symbols missing).
    pub minute_quotes: Vec<Vec<(SymbolId, Quote)>>,
    /// Halt start and end events.
    pub halts: Vec<Halt>,
    /// Catalysts drawn, by symbol.
    pub catalysts: Vec<(u32, CatalystDraw)>,
    /// Per-symbol measurements.
    pub stats: Vec<RenderStats>,
    /// Per-symbol minute bars, when `keep_rows`.
    pub rows: Vec<Vec<Bar>>,
    /// Truth labels, when `want_truth` (catalyst ids filled by the caller).
    pub truth: Vec<TruthSymbolDay>,
}

/// The parts of the generator that do not change from day to day, plus reusable buffers.
#[derive(Debug, Clone)]
pub struct Generator {
    /// Per-symbol parameters.
    pub params: Vec<SymbolParams>,
    /// Scripts.
    pub scripts: ScriptPlan,
    /// Regime chain.
    pub chain: Chain,
    /// Base seed (scripts and universe draw from it).
    pub base_seed: u64,
    /// Catalyst rate per symbol-session.
    pub catalyst_rate: f64,
    /// Generate halts.
    pub halts: bool,
    /// Multiplier on every directional term (`MarketConfig::drift_scale`, 1 by default).
    pub drift_scale: f64,
    lat_a: Vec<MinuteLatent>,
    lat_b: Vec<MinuteLatent>,
    row: Vec<Bar>,
    qrow: Vec<Option<Quote>>,
}

impl Generator {
    /// A generator over these symbols and scripts.
    pub fn new(
        params: Vec<SymbolParams>,
        scripts: ScriptPlan,
        chain: Chain,
        base_seed: u64,
        catalyst_rate: f64,
        halts: bool,
    ) -> Self {
        Self {
            params,
            scripts,
            chain,
            base_seed,
            catalyst_rate,
            halts,
            drift_scale: 1.0,
            lat_a: Vec::new(),
            lat_b: Vec::new(),
            row: Vec::new(),
            qrow: Vec::new(),
        }
    }

    fn skeleton(
        &self,
        seed: u64,
        sym: usize,
        ctx: &DayContext<'_>,
        st: &SymbolState,
        m: &MarketDay,
    ) -> Skeleton {
        let p = &self.params[sym];
        if p.is_benchmark {
            return skeleton::benchmark(seed, sym as u32, ctx.key, m);
        }
        let ov = self.scripts.symbol(self.base_seed, sym as u32, ctx.offset);
        skeleton::draw(seed, sym as u32, ctx.key, p, st, m, &ov, self.catalyst_rate)
    }

    /// Generates one day, advancing `market_state` and `states[..n_active]`.
    pub fn day(
        &mut self,
        ctx: &DayContext<'_>,
        market_state: &mut MarketState,
        states: &mut [SymbolState],
    ) -> DayResult {
        let shape = ctx.shape;
        let n = shape.len();
        let mo = self.scripts.market(ctx.offset);
        let m = regime::draw_day(ctx.seed, ctx.key, &self.chain, *market_state, mo)
            .with_drift_scale(self.drift_scale);
        let f = FactorPaths::generate(ctx.seed, ctx.key, &m, shape);
        let alt = ctx.splice.map(|(s, minute)| {
            let m2 = regime::draw_day(s, ctx.key, &self.chain, *market_state, mo)
                .with_drift_scale(self.drift_scale);
            let f2 = FactorPaths::generate(s, ctx.key, &m2, shape);
            (s, minute, m2, f2)
        });

        let mut minute_bars: Vec<Vec<(SymbolId, Bar)>> =
            (0..n).map(|_| Vec::with_capacity(ctx.n_active)).collect();
        let mut minute_quotes: Vec<Vec<(SymbolId, Quote)>> =
            (0..n).map(|_| Vec::with_capacity(ctx.n_active)).collect();
        let mut halts = Vec::new();
        let mut catalysts = Vec::new();
        let mut stats = Vec::with_capacity(ctx.n_active);
        let mut rows = Vec::new();
        let mut truth = Vec::new();
        let blank = Bar {
            ts: ctx.first_ts,
            o: 1.0,
            h: 1.0,
            l: 1.0,
            c: 1.0,
            v: 0.0,
            vwap: 1.0,
            n: 0,
            session: Session::Pre,
        };
        self.row.clear();
        self.row.resize(n, blank);
        self.qrow.clear();
        self.qrow.resize(n, None);

        for sym in 0..ctx.n_active {
            let st = states[sym];
            let sk = self.skeleton(ctx.seed, sym, ctx, &st, &m);
            let inp = PathInputs {
                params: &self.params[sym],
                skeleton: &sk,
                market: &m,
                factors: &f,
                shape,
            };
            path::simulate(ctx.seed, sym as u32, ctx.key, &inp, &mut self.lat_a);
            let mut labels = sk;
            if let Some((s2, minute, m2, f2)) = &alt {
                let sk2 = self.skeleton(*s2, sym, ctx, &st, m2);
                let inp2 = PathInputs {
                    params: &self.params[sym],
                    skeleton: &sk2,
                    market: m2,
                    factors: f2,
                    shape,
                };
                path::simulate(*s2, sym as u32, ctx.key, &inp2, &mut self.lat_b);
                let from = (shape.n_pre + usize::from(*minute)).min(n);
                self.lat_a[from..].copy_from_slice(&self.lat_b[from..]);
                labels = sk2;
            }
            // Symbol-day scripts of the case library (WP-46): a scripted line replaces the latent
            // path and its gap; spread, volume and a forced halt change the render.
            let mut logp0 = st.logp + sk.gap;
            let scripted = match self.scripts.day.path(sym as u32, ctx.offset) {
                Some(spec) => {
                    logp0 = scripted::apply_path(spec, shape, &mut self.lat_a, st.last_close);
                    true
                }
                None => false,
            };
            let mods = self.scripts.day.render_mods(sym as u32, ctx.offset);
            let mut params = self.params[sym];
            if let Some(bps) = mods.spread_bps {
                params.spread_bps = bps;
            }
            // Multiplying by 1 is exact, so an unscripted symbol-day is bit-identical.
            for l in &mut self.lat_a {
                l.volume *= mods.volume_mult;
            }
            let rin = RenderInputs {
                symbol: SymbolId(sym as u32),
                params: &params,
                shape,
                first_ts: ctx.first_ts,
                logp: logp0,
                last_close: st.last_close,
                halts: self.halts,
                forced_halt: mods.halt,
            };
            let rs = render::render(&rin, &self.lat_a, &mut self.row, &mut self.qrow, &mut halts);
            let id = SymbolId(sym as u32);
            for t in 0..n {
                minute_bars[t].push((id, self.row[t]));
                if let Some(q) = self.qrow[t] {
                    minute_quotes[t].push((id, q));
                }
            }
            if ctx.keep_rows {
                rows.push(self.row.clone());
            }
            if let Some(c) = sk.catalyst {
                catalysts.push((sym as u32, c));
            }
            if ctx.want_truth {
                let factor = self.params[sym].is_benchmark;
                truth.push(TruthSymbolDay {
                    symbol: id,
                    day: ctx.day,
                    episode: if factor {
                        PatternKind::Neutral
                    } else {
                        labels.episode
                    },
                    episode_day: labels.episode_day,
                    episode_len: labels.episode_len,
                    day_type: labels.day_type,
                    knots: labels.profile.to_vec(),
                    sigma_day: labels.sigma_day,
                    gap: if scripted { logp0 - st.logp } else { sk.gap },
                    catalyst: None,
                    hod_min: rs.hod_min,
                    lod_min: rs.lod_min,
                    halts: rs.halts,
                    scripted,
                });
            }
            states[sym] = SymbolState {
                logp: rs.logp,
                h: labels.h,
                episode: labels.carry_episode,
                last_close: rs.last_close,
            };
            stats.push(rs);
        }
        let market = alt.map_or(m, |(_, _, m2, _)| m2);
        *market_state = MarketState {
            regime: Some(market.regime),
            h: market.h,
        };
        DayResult {
            market,
            minute_bars,
            minute_quotes,
            halts,
            catalysts,
            stats,
            rows,
            truth,
        }
    }
}
