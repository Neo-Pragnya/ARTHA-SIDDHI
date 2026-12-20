//! Intraday feature assembly (docs/06 §3): today's state and the 5-minute indicators.

use crate::config::FeatureConfig;
use crate::indicator::Indicator;
use crate::ma::Ema;
use crate::osc::{Adx, EfficiencyRatio, Macd, Rsi};
use crate::range::{Atr, Donchian};
use crate::ring::Ring;
use crate::session::{OpeningRange, Pivots, RvolTod, SESSION_MINUTES, SessionVwap};
use crate::vol::{MINUTES_PER_YEAR, RealizedVar};
use artha_core::features::IntradayFeatures;
use artha_core::market::Bar;
use artha_core::time::{MINUTE_MS, Ts};

/// Indicators on regular-session 5-minute bars; they carry across sessions.
#[derive(Debug, Clone)]
pub(crate) struct FiveMin {
    atr: Atr,
    ema9: Ema,
    ema20: Ema,
    rsi: Rsi,
    adx: Adx,
    macd: Macd,
    out: [Option<f64>; 6],
}

impl FiveMin {
    fn new() -> Self {
        Self {
            atr: Atr::new(14),
            ema9: Ema::new(9),
            ema20: Ema::new(20),
            rsi: Rsi::new(14),
            adx: Adx::new(14),
            macd: Macd::default(),
            out: [None; 6],
        }
    }

    fn update(&mut self, b: &Bar) {
        self.out = [
            self.atr.update(b),
            self.ema9.update(&b.c),
            self.ema20.update(&b.c),
            self.rsi.update(&b.c),
            self.adx.update(b).map(|a| a.adx),
            self.macd.update(&b.c).map(|m| m.hist),
        ];
    }

    /// Writes the held 5-minute values (they hold between boundaries and across the open).
    pub(crate) fn write(&self, f: &mut IntradayFeatures) {
        let [atr, e9, e20, rsi, adx, hist] = self.out;
        f.atr_5m = atr;
        f.ema9_5m = e9;
        f.ema20_5m = e20;
        f.rsi_5m = rsi;
        f.adx_5m = adx;
        f.macd_hist_5m = hist;
        f.ema_trend = match (e9, e20, atr) {
            (Some(a), Some(b), Some(t)) if t > 0.0 => Some((a - b) / t),
            _ => None,
        };
    }
}

/// Today's intraday state.
#[derive(Debug, Clone)]
pub(crate) struct Intraday {
    open_ts: Ts,
    session_len: u16,
    session_open: Option<f64>,
    ln_open: f64,
    last_m: Option<u16>,
    day_high: f64,
    day_low: f64,
    hod_m: u16,
    lod_m: u16,
    pre_hi: f64,
    pre_lo: f64,
    pre_vol: f64,
    or: OpeningRange,
    vwap: SessionVwap,
    vwap_hist: Ring<f64>,
    above: u32,
    minutes: u32,
    crosses: u32,
    side: i8,
    lcloses: Ring<f64>,
    rv_sum: f64,
    rv_n: u32,
    er: EfficiencyRatio,
    hl30: Donchian,
    pivots: Pivots,
    higher_lows: u32,
    lower_highs: u32,
    last_ph: Option<f64>,
    last_pl: Option<f64>,
    sigma2_day: Option<f64>,
    cum_share: Vec<f64>,
    /// Time-of-day volume profile (persists across sessions).
    pub(crate) rvol: RvolTod,
    /// 5-minute indicators (persist across sessions).
    pub(crate) five: FiveMin,
    /// Today's realised variance from 5-minute bars.
    pub(crate) rv5: RealizedVar,
}

impl Intraday {
    pub(crate) fn new(cfg: &FeatureConfig) -> Self {
        Self {
            open_ts: Ts::EPOCH,
            session_len: SESSION_MINUTES as u16,
            session_open: None,
            ln_open: 0.0,
            last_m: None,
            day_high: f64::MIN,
            day_low: f64::MAX,
            hod_m: 0,
            lod_m: 0,
            pre_hi: f64::MIN,
            pre_lo: f64::MAX,
            pre_vol: 0.0,
            or: OpeningRange::new(cfg.opening_range_min),
            vwap: SessionVwap::new(),
            vwap_hist: Ring::new(16),
            above: 0,
            minutes: 0,
            crosses: 0,
            side: 0,
            lcloses: Ring::new(31),
            rv_sum: 0.0,
            rv_n: 0,
            er: EfficiencyRatio::new(cfg.efficiency_n as usize),
            hl30: Donchian::new(30),
            pivots: Pivots::new(cfg.pivot_k as usize),
            higher_lows: 0,
            lower_highs: 0,
            last_ph: None,
            last_pl: None,
            sigma2_day: None,
            cum_share: Vec::with_capacity(SESSION_MINUTES),
            rvol: RvolTod::new(cfg.rvol_days as usize),
            five: FiveMin::new(),
            rv5: RealizedVar::new(),
        }
    }

    /// Clears today's state for a session opening at `open_ts` with `session_len` minutes.
    pub(crate) fn reset_day(&mut self, open_ts: Ts, session_len: u16) {
        self.open_ts = open_ts;
        self.session_len = session_len.max(1);
        self.session_open = None;
        self.last_m = None;
        self.day_high = f64::MIN;
        self.day_low = f64::MAX;
        self.pre_hi = f64::MIN;
        self.pre_lo = f64::MAX;
        self.pre_vol = 0.0;
        self.or.reset();
        self.vwap.reset();
        self.vwap_hist.clear();
        self.above = 0;
        self.minutes = 0;
        self.crosses = 0;
        self.side = 0;
        self.lcloses.clear();
        self.rv_sum = 0.0;
        self.rv_n = 0;
        self.er.reset();
        self.hl30.reset();
        self.pivots.reset();
        self.higher_lows = 0;
        self.lower_highs = 0;
        self.last_ph = None;
        self.last_pl = None;
        self.sigma2_day = None;
        self.rv5.reset();
    }

    /// Sets the day's variance forecast (`sigma_day`, session std as a fraction) and the cumulative
    /// seasonal share `U_t` per minute of session.
    pub(crate) fn set_vol_context(&mut self, sigma_day: f64, cum_share: &[f64]) {
        self.sigma2_day = (sigma_day.is_finite() && sigma_day > 0.0).then_some(sigma_day * sigma_day);
        self.cum_share.clear();
        let n = cum_share.len().min(SESSION_MINUTES);
        self.cum_share.extend_from_slice(&cum_share[..n]);
    }

    /// Minute of session of `ts` from today's open.
    pub(crate) fn minute_of(&self, ts: Ts) -> u16 {
        (ts.ms_since(self.open_ts).max(0) / MINUTE_MS) as u16
    }

    /// Regular-session length in minutes.
    pub(crate) fn session_len(&self) -> u16 {
        self.session_len
    }

    /// Last minute of session fed today.
    pub(crate) fn last_minute(&self) -> Option<u16> {
        self.last_m
    }

    /// A pre-market bar.
    pub(crate) fn on_pre(&mut self, b: &Bar, f: &mut IntradayFeatures) {
        self.pre_hi = self.pre_hi.max(b.h);
        self.pre_lo = self.pre_lo.min(b.l);
        self.pre_vol += b.v;
        f.premkt_high = Some(self.pre_hi);
        f.premkt_low = Some(self.pre_lo);
        f.premkt_volume = Some(self.pre_vol);
    }

    /// A completed regular-session 5-minute bar.
    pub(crate) fn on_5m(&mut self, b: &Bar, f: &mut IntradayFeatures) {
        self.five.update(b);
        self.five.write(f);
        self.rv5.update(b);
        if let Some(p) = self.pivots.update(b) {
            if let Some(h) = p.high {
                self.lower_highs = match self.last_ph {
                    Some(prev) if h < prev => self.lower_highs + 1,
                    _ => 0,
                };
                self.last_ph = Some(h);
            }
            if let Some(l) = p.low {
                self.higher_lows = match self.last_pl {
                    Some(prev) if l > prev => self.higher_lows + 1,
                    _ => 0,
                };
                self.last_pl = Some(l);
            }
        }
        f.higher_lows = Some(f64::from(self.higher_lows));
        f.lower_highs = Some(f64::from(self.lower_highs));
        f.last_pivot_high = self.last_ph;
        f.last_pivot_low = self.last_pl;
    }

    /// A regular-session one-minute bar at minute `m`; returns the minutes found missing before it,
    /// or `None` if the bar is not later than the last one fed (ignored).
    #[allow(clippy::many_single_char_names)]
    pub(crate) fn on_regular(&mut self, b: &Bar, m: u16, f: &mut IntradayFeatures) -> Option<u16> {
        let missing = match self.last_m {
            Some(lm) if m <= lm => return None,
            Some(lm) => m - lm - 1,
            None => m,
        };
        self.last_m = Some(m);
        let lc = b.c.ln();
        let open = if let Some(o) = self.session_open {
            o
        } else {
            self.session_open = Some(b.o);
            self.ln_open = b.o.ln();
            f.session_open = Some(b.o);
            f.gap_pct = f.prev_close.map(|pc| b.o / pc - 1.0);
            f.higher_lows = Some(0.0);
            f.lower_highs = Some(0.0);
            b.o
        };
        f.last = Some(b.c);
        f.ret_open = Some(lc - self.ln_open);

        // Extremes of the day.
        if b.h > self.day_high {
            self.day_high = b.h;
            self.hod_m = m;
        }
        if b.l < self.day_low {
            self.day_low = b.l;
            self.lod_m = m;
        }
        let (hi, lo) = (self.day_high, self.day_low);
        f.day_high = Some(hi);
        f.day_low = Some(lo);
        f.range_pos = (hi > lo).then(|| (b.c - lo) / (hi - lo));
        f.hod_age_min = Some(f64::from(m - self.hod_m));
        f.lod_age_min = Some(f64::from(m - self.lod_m));
        f.pullback_depth = if b.c >= open {
            (hi > open).then(|| (hi - b.c) / (hi - open))
        } else {
            (open > lo).then(|| (b.c - lo) / (open - lo))
        };

        // Opening range.
        if let Some((oh, ol)) = self.or.update(&(m, *b)) {
            f.or_high = Some(oh);
            f.or_low = Some(ol);
            f.or_break = Some(if b.c > oh {
                1.0
            } else if b.c < ol {
                -1.0
            } else {
                0.0
            });
        }

        // VWAP family.
        let vwap = self.vwap.update(b);
        f.vwap = vwap;
        f.dollar_volume = Some(self.vwap.dollar_volume());
        self.minutes += 1;
        if let Some(v) = vwap {
            self.vwap_hist.push(v);
            let side: i8 = if b.c > v {
                1
            } else if b.c < v {
                -1
            } else {
                0
            };
            if side > 0 {
                self.above += 1;
            }
            if side != 0 {
                if self.side != 0 && side != self.side {
                    self.crosses += 1;
                }
                self.side = side;
            }
            f.vwap_slope = self
                .vwap_hist
                .is_full()
                .then(|| self.vwap_hist.front().map(|v0| (v / v0 - 1.0) * 1e4 / 15.0))
                .flatten();
        }
        f.above_vwap_frac = Some(f64::from(self.above) / f64::from(self.minutes));
        f.vwap_cross_count = Some(f64::from(self.crosses));

        // Returns and realised variance of one-minute log returns.
        let prev_lc = self.lcloses.back(0).unwrap_or(self.ln_open);
        let r = lc - prev_lc;
        self.rv_sum += r * r;
        self.rv_n += 1;
        self.lcloses.push(lc);
        f.ret_5m = self.lcloses.back(5).map(|x| lc - x);
        f.ret_15m = self.lcloses.back(15).map(|x| lc - x);
        f.ret_30m = self.lcloses.back(30).map(|x| lc - x);
        f.rv_intraday = Some((self.rv_sum / f64::from(self.rv_n) * MINUTES_PER_YEAR).sqrt());
        f.rv_pace = self.sigma2_day.and_then(|s2| {
            let u = *self.cum_share.get(usize::from(m))?;
            (u > 0.0).then(|| self.rv_sum / (s2 * u))
        });

        f.rvol_tod = self.rvol.update(&(m, b.v));
        f.efficiency_30m = self.er.update(&b.c);
        if let Some(d) = self.hl30.update(b) {
            f.high_30m = Some(d.high);
            f.low_30m = Some(d.low);
        }

        // Ratios to the 5-minute ATR.
        let atr = f.atr_5m.filter(|a| *a > 0.0);
        f.vwap_dist_atr = atr.and_then(|a| vwap.map(|v| (b.c - v) / a));
        f.range_30m_atr = atr.and_then(|a| Some((f.high_30m? - f.low_30m?) / a));

        f.minute_of_session = Some(m);
        f.frac_session = Some((f64::from(m + 1) / f64::from(self.session_len)).min(1.0));
        Some(missing)
    }
}
