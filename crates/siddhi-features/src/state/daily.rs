//! Daily feature assembly (docs/06 §4), updated once per completed session.

use crate::config::FeatureConfig;
use crate::indicator::Indicator;
use crate::ma::{Ema, Sma};
use crate::osc::{Adx, Rsi};
use crate::range::{Atr, Bollinger, Donchian, Squeeze};
use crate::ring::{Ring, Window};
use crate::stats::ZScore;
use crate::vol::{EwmaVar, HvCloseClose, HvYangZhang, SESSIONS_PER_YEAR};
use artha_core::features::DailyFeatures;
use artha_core::market::Bar;

/// Sessions of Bollinger bandwidth kept for its percentile.
const BBW_WINDOW: usize = 120;
/// Fewest bandwidths needed before the percentile is given.
const BBW_MIN: usize = 60;

/// Daily indicators and rolling state of one symbol.
#[derive(Debug, Clone)]
pub(crate) struct Daily {
    atr: Atr,
    hv_cc: HvCloseClose,
    hv_yz: HvYangZhang,
    ewma: EwmaVar,
    sma20: Sma,
    sma50: Sma,
    ema20: Ema,
    adx: Adx,
    rsi: Rsi,
    bb: Bollinger,
    squeeze: Squeeze,
    don20: Donchian,
    don10: Donchian,
    ranges: Ring<f64>,
    closes: Ring<f64>,
    vol20: Window,
    dvol20: Window,
    vol5: Window,
    ret_z: ZScore,
    bbw: Ring<f64>,
    sma20_hist: Ring<f64>,
    pairs: Ring<(f64, f64)>,
    rv: Ring<f64>,
    squeeze_days: u32,
    up: u32,
    down: u32,
    sessions: u32,
    float_shares: f64,
    is_benchmark: bool,
}

impl Daily {
    pub(crate) fn new(cfg: &FeatureConfig, float_shares: f64, is_benchmark: bool) -> Self {
        Self {
            atr: Atr::new(14),
            hv_cc: HvCloseClose::new(20),
            hv_yz: HvYangZhang::new(20),
            ewma: EwmaVar::new(cfg.ewma_lambda),
            sma20: Sma::new(20),
            sma50: Sma::new(50),
            ema20: Ema::new(20),
            adx: Adx::new(14),
            rsi: Rsi::new(14),
            bb: Bollinger::new(20, 2.0),
            squeeze: Squeeze::default(),
            don20: Donchian::new(20),
            don10: Donchian::new(10),
            ranges: Ring::new(7),
            closes: Ring::new(21),
            vol20: Window::new(20),
            dvol20: Window::new(20),
            vol5: Window::new(5),
            ret_z: ZScore::new(60),
            bbw: Ring::new(BBW_WINDOW),
            sma20_hist: Ring::new(6),
            pairs: Ring::new(60),
            rv: Ring::new(22),
            squeeze_days: 0,
            up: 0,
            down: 0,
            sessions: 0,
            float_shares,
            is_benchmark,
        }
    }

    /// Completed sessions fed.
    pub(crate) fn sessions(&self) -> u32 {
        self.sessions
    }

    /// Last completed close.
    pub(crate) fn last_close(&self) -> Option<f64> {
        self.closes.back(0)
    }

    /// Records one session's realised variance (from 5-minute returns).
    pub(crate) fn push_rv(&mut self, rv: f64) {
        self.rv.push(rv);
    }

    /// Writes `rv_d1`, `rv_w`, `rv_m`.
    pub(crate) fn write_rv(&self, f: &mut DailyFeatures) {
        let mean_last = |k: usize| {
            (self.rv.len() >= k).then(|| (0..k).filter_map(|i| self.rv.back(i)).sum::<f64>() / k as f64)
        };
        f.rv_d1 = self.rv.back(0);
        f.rv_w = mean_last(5);
        f.rv_m = mean_last(22);
    }

    #[allow(clippy::many_single_char_names)]
    /// Feeds one completed daily bar; `bench_ret` is the benchmark's log return of the same session.
    pub(crate) fn push(&mut self, b: &Bar, bench_ret: Option<f64>, f: &mut DailyFeatures) {
        self.sessions += 1;
        f.sessions = self.sessions;
        let c = b.c;
        let prev = self.closes.back(0);
        let ret = prev.map(|p| (c / p).ln());
        self.closes.push(c);
        f.close = Some(c);
        f.prev_close = prev;
        let back = |k: usize| self.closes.back(k).map(|x| (c / x).ln());
        f.ret_1d = back(1);
        f.ret_5d = back(5);
        f.ret_20d = back(20);

        let atr = self.atr.update(b);
        f.atr14 = atr;
        f.atr_pct = atr.map(|a| a / c);
        f.hv20_cc = self.hv_cc.update(&c);
        f.hv20_yz = self.hv_yz.update(b);
        if let Some(r) = ret {
            f.ewma_vol = self.ewma.update(&r).map(|v| (v * SESSIONS_PER_YEAR).sqrt());
            f.ret_z = self.ret_z.update(&r);
        }

        let sma20 = self.sma20.update(&c);
        f.sma20 = sma20;
        f.sma50 = self.sma50.update(&c);
        f.ema20 = self.ema20.update(&c);
        if let Some(s) = sma20 {
            self.sma20_hist.push(s);
        }
        f.sma20_slope = match (self.sma20_hist.is_full(), self.sma20_hist.front(), sma20, atr) {
            (true, Some(s0), Some(s), Some(a)) if a > 0.0 => Some((s - s0) / a),
            _ => None,
        };
        f.adx14 = self.adx.update(b).map(|a| a.adx);
        f.rsi14 = self.rsi.update(&c);

        let bb = self.bb.update(&c);
        f.bb_pctb = bb.and_then(|x| x.pctb);
        f.bb_width = bb.and_then(|x| x.bandwidth);
        if let Some(w) = f.bb_width {
            self.bbw.push(w);
            f.bb_width_pctile = (self.bbw.len() >= BBW_MIN)
                .then(|| self.bbw.iter().filter(|x| *x <= w).count() as f64 / self.bbw.len() as f64);
        }
        let sq = self.squeeze.update(b);
        if let Some(on) = sq {
            self.squeeze_days = if on { self.squeeze_days + 1 } else { 0 };
            f.squeeze_days = Some(f64::from(self.squeeze_days));
        }
        f.squeeze_on = sq;

        let d20 = self.don20.update(b);
        f.donchian_high20 = d20.map(|d| d.high);
        f.donchian_low20 = d20.map(|d| d.low);
        f.dist_high20 = d20.map(|d| c / d.high - 1.0);
        let range = b.h - b.l;
        self.ranges.push(range);
        f.nr7 = self
            .ranges
            .is_full()
            .then(|| (1..7).all(|k| self.ranges.back(k).is_some_and(|r| range < r)));
        f.range10_pct = self.don10.update(b).map(|d| (d.high - d.low) / c);

        if let Some(p) = prev {
            (self.up, self.down) = if c > p {
                (self.up + 1, 0)
            } else if c < p {
                (0, self.down + 1)
            } else {
                (0, 0)
            };
            f.up_streak = Some(f64::from(self.up));
            f.down_streak = Some(f64::from(self.down));
        }

        self.vol20.push(b.v);
        self.dvol20.push(b.vwap * b.v);
        self.vol5.push(b.v);
        f.adv20 = self.vol20.is_full().then(|| self.vol20.mean());
        f.dollar_adv20 = self.dvol20.is_full().then(|| self.dvol20.mean());
        f.float_rotation_5d =
            (self.vol5.is_full() && self.float_shares > 0.0).then(|| self.vol5.sum() / self.float_shares);

        let bench = if self.is_benchmark { ret } else { bench_ret };
        if let (Some(r), Some(rb)) = (ret, bench.filter(|x| x.is_finite())) {
            self.pairs.push((rb, r));
        }
        f.beta60 = self.beta();
        f.rs20 = (self.pairs.len() >= 20)
            .then(|| {
                f.ret_20d.map(|r20| {
                    r20 - (0..20)
                        .filter_map(|i| self.pairs.back(i))
                        .map(|p| p.0)
                        .sum::<f64>()
                })
            })
            .flatten();
    }

    /// OLS slope of symbol returns on benchmark returns over the last 60 paired sessions.
    fn beta(&self) -> Option<f64> {
        if !self.pairs.is_full() {
            return None;
        }
        let n = self.pairs.len() as f64;
        let (sx, sy) = self
            .pairs
            .iter()
            .fold((0.0, 0.0), |(a, b), (x, y)| (a + x, b + y));
        let (mx, my) = (sx / n, sy / n);
        let (sxy, sxx) = self.pairs.iter().fold((0.0, 0.0), |(a, b), (x, y)| {
            (a + (x - mx) * (y - my), b + (x - mx) * (x - mx))
        });
        (sxx > 0.0).then(|| sxy / sxx)
    }
}
