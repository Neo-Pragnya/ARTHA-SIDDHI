//! `SymbolState` against naive recomputation, point-in-time checks and data-quality edges.

use crate::naive;
use crate::testutil::{Rng, close, daily_bar, day_bars, trading_days};
use crate::*;
use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::market::{Bar, Quote, SymbolInfo};
use artha_core::samples;
use artha_core::time::{MINUTE_MS, Session, Timeframe, TradingDay};

struct Fixture {
    st: SymbolState,
    days: Vec<TradingDay>,
    daily: Vec<Bar>,
}

fn info() -> SymbolInfo {
    SymbolInfo {
        float_shares: 5e6,
        ..samples::symbol_info()
    }
}

/// `n_daily` daily bars and minute sessions for the last `n_min` of those days; the next day is `days[n_daily]`.
fn fixture(n_daily: usize, n_min: usize) -> Fixture {
    let days = trading_days(TradingDay::from_ymd(2025, 2, 3).unwrap(), n_daily + 5);
    let mut r = Rng::new(42);
    let mut prev = 20.0;
    let daily: Vec<Bar> = days[..n_daily]
        .iter()
        .map(|d| {
            let b = daily_bar(*d, prev, &mut r);
            prev = b.c;
            b
        })
        .collect();
    let minutes: Vec<Vec<Bar>> = days[n_daily - n_min..n_daily]
        .iter()
        .enumerate()
        .map(|(i, d)| day_bars(*d, 100 + i as u64, 20.0))
        .collect();
    let mut st = SymbolState::new(&info(), &FeatureConfig::default());
    st.warm_up(&daily, &minutes, &[]);
    Fixture { st, days, daily }
}

fn regular(bars: &[Bar]) -> Vec<Bar> {
    bars.iter()
        .copied()
        .filter(|b| b.session == Session::Regular)
        .collect()
}

/// Naive 5-minute bars of a regular session (grouped by minute of session / 5).
fn naive_5m(reg: &[Bar]) -> Vec<Bar> {
    let open = reg[0].ts;
    let mut out: Vec<Bar> = Vec::new();
    let mut key = -1;
    for b in reg {
        let k = b.ts.ms_since(open) / (5 * MINUTE_MS);
        if k == key {
            let a = out.last_mut().unwrap();
            a.h = a.h.max(b.h);
            a.l = a.l.min(b.l);
            a.c = b.c;
        } else {
            key = k;
            out.push(*b);
        }
    }
    out
}

#[test]
fn intraday_features_match_naive() {
    let mut fx = fixture(70, 10);
    let day = fx.days[70];
    let bars = day_bars(day, 7, fx.daily[69].c * 1.02);
    fx.st.on_session_open(day);
    let prev_close = fx.daily[69].c;
    let mut reg: Vec<Bar> = Vec::new();
    let mut pre: Vec<Bar> = Vec::new();
    let mut last_atr = fx.st.features().intraday.atr_5m;
    for b in &bars {
        let f = fx.st.on_minute(b, None, None).clone();
        let i = &f.intraday;
        match b.session {
            Session::Pre => {
                pre.push(*b);
                assert_eq!(
                    i.premkt_high,
                    Some(pre.iter().map(|x| x.h).fold(f64::MIN, f64::max))
                );
                assert_eq!(
                    i.premkt_low,
                    Some(pre.iter().map(|x| x.l).fold(f64::MAX, f64::min))
                );
                assert!(close(
                    i.premkt_volume.unwrap(),
                    pre.iter().map(|x| x.v).sum(),
                    1e-12
                ));
                assert_eq!(i.last, None);
            }
            Session::Regular => {
                reg.push(*b);
                let m = reg.len() - 1;
                let o = reg[0].o;
                assert_eq!(i.minute_of_session, Some(m as u16));
                assert!(close(i.frac_session.unwrap(), (m + 1) as f64 / 390.0, 1e-12));
                assert_eq!(
                    (i.last, i.session_open, i.prev_close),
                    (Some(b.c), Some(o), Some(prev_close))
                );
                assert!(close(i.gap_pct.unwrap(), o / prev_close - 1.0, 1e-12));
                assert!(close(i.ret_open.unwrap(), (b.c / o).ln(), 1e-9));
                let hi = reg.iter().map(|x| x.h).fold(f64::MIN, f64::max);
                let lo = reg.iter().map(|x| x.l).fold(f64::MAX, f64::min);
                assert_eq!((i.day_high, i.day_low), (Some(hi), Some(lo)));
                let hod = reg.iter().rposition(|x| x.h == hi).unwrap();
                assert_eq!(
                    i.hod_age_min,
                    Some((m - reg.iter().position(|x| x.h == hi).unwrap()) as f64)
                );
                assert!(hod <= m);
                assert!(close(i.range_pos.unwrap(), (b.c - lo) / (hi - lo), 1e-12));
                let vw = naive::vwap(&reg)[m].unwrap();
                assert!(close(i.vwap.unwrap(), vw, 1e-9));
                let dv: f64 = reg.iter().map(|x| x.vwap * x.v).sum();
                assert!(close(i.dollar_volume.unwrap(), dv, 1e-9));
                let want5 = (m >= 5).then(|| (b.c / reg[m - 5].c).ln());
                assert_eq!(i.ret_5m.is_some(), want5.is_some());
                if let (Some(g), Some(w)) = (i.ret_5m, want5) {
                    assert!((g - w).abs() < 1e-12);
                }
                let mut rv = (reg[0].c / o).ln().powi(2);
                for k in 1..=m {
                    rv += (reg[k].c / reg[k - 1].c).ln().powi(2);
                }
                assert!(close(
                    i.rv_intraday.unwrap(),
                    (rv / (m + 1) as f64 * 252.0 * 390.0).sqrt(),
                    1e-9
                ));
                if m >= 29 {
                    let w = &reg[m - 29..=m];
                    assert_eq!(i.high_30m, Some(w.iter().map(|x| x.h).fold(f64::MIN, f64::max)));
                    assert_eq!(i.low_30m, Some(w.iter().map(|x| x.l).fold(f64::MAX, f64::min)));
                } else {
                    assert_eq!(i.high_30m, None);
                }
                if m >= 14 {
                    let w = &reg[..15];
                    assert_eq!(i.or_high, Some(w.iter().map(|x| x.h).fold(f64::MIN, f64::max)));
                } else {
                    assert_eq!(i.or_high, None);
                }
                let vws = naive::vwap(&reg);
                let above = (0..=m).filter(|&k| reg[k].c > vws[k].unwrap()).count();
                assert!(close(
                    i.above_vwap_frac.unwrap(),
                    above as f64 / (m + 1) as f64,
                    1e-12
                ));
                // 5-minute values change only when a 5-minute bar completes.
                if !(m + 1).is_multiple_of(5) {
                    assert_eq!(i.atr_5m, last_atr, "atr_5m moved inside a bucket at minute {m}");
                }
                last_atr = i.atr_5m;
                assert!(i.atr_5m.is_some(), "carried from the warm-up sessions");
                assert_eq!(f.daily, fx.st.features().daily);
                assert_eq!(i.rv_pace, None, "no vol context set");
                assert_eq!(f.quality.bars_missing_today, 0);
            }
            _ => {}
        }
    }
    // The day's realised variance equals the naive 5-minute sum.
    let rv5 = naive::realized(&naive_5m(&reg));
    let f = fx.st.on_session_close(day, None).clone();
    assert!(close(f.daily.rv_d1.unwrap(), rv5.last().unwrap().unwrap(), 1e-9));
    let d = fx.st.bars(Timeframe::D1).last().copied().unwrap();
    assert_eq!((d.o, d.c, d.ts), (reg[0].o, reg[389].c, reg[0].ts));
    assert_eq!(f.daily.close, Some(reg[389].c));
    assert_eq!(f.daily.sessions, 71);
}

#[test]
fn features_never_read_a_bar_in_progress() {
    let fx = fixture(70, 10);
    let day = fx.days[70];
    let bars = day_bars(day, 9, 20.0);
    let (mut a, mut b) = (fx.st.clone(), fx.st);
    a.on_session_open(day);
    b.on_session_open(day);
    // Feed up to 09:57 (minute 27, the third minute of a 5-minute bucket).
    let k = 150 + 27;
    for bar in &bars[..k] {
        a.on_minute(bar, None, None);
        b.on_minute(bar, None, None);
    }
    let x = bars[k];
    let spike = Bar {
        h: x.h * 1.5,
        c: x.c * 1.4,
        vwap: x.vwap * 1.2,
        v: x.v * 50.0,
        ..x
    };
    let fa = a.on_minute(&x, None, None).intraday.clone();
    let fb = b.on_minute(&spike, None, None).intraday.clone();
    assert_ne!(fa.last, fb.last);
    for (name, ga, gb) in [
        ("atr_5m", fa.atr_5m, fb.atr_5m),
        ("ema9_5m", fa.ema9_5m, fb.ema9_5m),
        ("ema20_5m", fa.ema20_5m, fb.ema20_5m),
        ("rsi_5m", fa.rsi_5m, fb.rsi_5m),
        ("adx_5m", fa.adx_5m, fb.adx_5m),
        ("macd_hist_5m", fa.macd_hist_5m, fb.macd_hist_5m),
        ("last_pivot_high", fa.last_pivot_high, fb.last_pivot_high),
    ] {
        assert_eq!(ga, gb, "{name} read the 5-minute bar in progress");
    }
    assert_eq!(a.bars(Timeframe::M5).len(), b.bars(Timeframe::M5).len());
    assert_eq!(a.bars(Timeframe::M5).last(), b.bars(Timeframe::M5).last());
    assert_eq!(
        a.features().daily,
        b.features().daily,
        "daily features are as of the previous close"
    );
}

#[test]
fn missing_invalid_and_zero_volume_bars() {
    let mut fx = fixture(70, 10);
    let day = fx.days[70];
    let reg = regular(&day_bars(day, 11, 20.0));
    fx.st.on_session_open(day);
    for b in &reg[..10] {
        fx.st.on_minute(b, None, None);
    }
    // Skip minutes 10 and 11.
    let f = fx.st.on_minute(&reg[12], None, None).clone();
    assert_eq!(f.quality.bars_missing_today, 2);
    assert!(f.quality.stale);
    assert_eq!(f.intraday.minute_of_session, Some(12));
    // A non-finite bar is not fed.
    let bad = Bar {
        h: f64::NAN,
        ..reg[13]
    };
    let g = fx.st.on_minute(&bad, None, None).clone();
    assert_eq!(g.quality.bars_missing_today, 3);
    assert_eq!(g.intraday.last, f.intraday.last);
    // A no-trade bar: price indicators see a flat bar, VWAP and volume are unchanged.
    let p = reg[12].c;
    let flat = Bar {
        o: p,
        h: p,
        l: p,
        c: p,
        v: 0.0,
        vwap: p,
        n: 0,
        ..reg[13]
    };
    let h = fx.st.on_minute(&flat, None, None).clone();
    assert_eq!(
        (h.intraday.vwap, h.intraday.dollar_volume),
        (f.intraday.vwap, f.intraday.dollar_volume)
    );
    assert_eq!(h.intraday.last, Some(p));
    assert!(!h.quality.stale);
    // Quotes give the spread; the latest one is kept.
    let q = Quote {
        bid: 19.99,
        ask: 20.01,
        ..samples::quote()
    };
    let s = fx
        .st
        .on_minute(&reg[14], Some(&q), None)
        .intraday
        .spread_bps
        .unwrap();
    assert!(close(s, 0.02 / 20.0 * 1e4, 1e-9));
    assert_eq!(fx.st.on_minute(&reg[15], None, None).intraday.spread_bps, Some(s));
    // Trailing minutes not received count at the close.
    let f = fx.st.on_session_close(day, None);
    assert_eq!(f.quality.bars_missing_today, 3 + (390 - 16));
}

#[test]
fn rv_pace_uses_the_vol_context() {
    let mut fx = fixture(70, 10);
    let day = fx.days[70];
    let reg = regular(&day_bars(day, 13, 20.0));
    fx.st.on_session_open(day);
    let cum: Vec<f64> = (1..=390).map(|t| f64::from(t) / 390.0).collect();
    fx.st.set_vol_context(0.02, &cum);
    let mut rv = 0.0;
    for (m, b) in reg.iter().take(60).enumerate() {
        let base = if m == 0 { b.o } else { reg[m - 1].c };
        rv += (b.c / base).ln().powi(2);
        let p = fx.st.on_minute(b, None, None).intraday.rv_pace.unwrap();
        assert!(close(p, rv / (0.0004 * cum[m]), 1e-9));
    }
    // Cleared at the next open.
    fx.st.on_session_close(day, None);
    fx.st.on_session_open(fx.days[71]);
    let next = regular(&day_bars(fx.days[71], 14, 20.0));
    assert_eq!(fx.st.on_minute(&next[0], None, None).intraday.rv_pace, None);
}

#[test]
fn warm_flag_and_daily_features() {
    let fx = fixture(60, 10);
    assert!(fx.st.features().quality.warm);
    assert!(!fixture(59, 10).st.features().quality.warm);
    assert!(!fixture(70, 9).st.features().quality.warm);
    let d = &fx.st.features().daily;
    let c: Vec<f64> = fx.daily.iter().map(|b| b.c).collect();
    assert_eq!(d.sessions, 60);
    assert!(close(d.sma20.unwrap(), naive::sma(&c, 20)[59].unwrap(), 1e-9));
    assert!(close(d.sma50.unwrap(), naive::sma(&c, 50)[59].unwrap(), 1e-9));
    assert!(close(
        d.atr14.unwrap(),
        naive::atr(&fx.daily, 14)[59].unwrap(),
        1e-9
    ));
    assert!(close(
        d.hv20_yz.unwrap(),
        naive::yang_zhang(&fx.daily, 20)[59].unwrap(),
        1e-9
    ));
    assert!(close(d.ret_5d.unwrap(), (c[59] / c[54]).ln(), 1e-12));
    let rets: Vec<f64> = c.windows(2).map(|w| (w[1] / w[0]).ln()).collect();
    assert!(close(
        d.ewma_vol.unwrap(),
        (naive::ewma(&rets, 0.94, 20)[58].unwrap() * 252.0).sqrt(),
        1e-9
    ));
    let v5: f64 = fx.daily[55..].iter().map(|b| b.v).sum();
    assert!(close(d.float_rotation_5d.unwrap(), v5 / 5e6, 1e-12));
    assert!(d.rv_d1.is_some() && d.rv_w.is_some());
    assert_eq!(d.rv_m, None, "22 sessions of minute history are needed");
    assert_eq!(d.beta60, None, "no benchmark given");
    assert_eq!(
        fx.st.features().intraday,
        artha_core::features::IntradayFeatures::default()
    );
    // A minute-history fixture covering the full session count gives rv_m.
    assert!(fixture(70, 22).st.features().daily.rv_m.is_some());
}

#[test]
fn beta_and_relative_strength_from_the_benchmark() {
    let days = trading_days(TradingDay::from_ymd(2025, 2, 3).unwrap(), 70);
    let mut r = Rng::new(5);
    let mut bench = Vec::new();
    let mut sym = Vec::new();
    let (mut pb, mut ps) = (100.0, 10.0);
    for d in &days {
        let b = daily_bar(*d, pb, &mut r);
        let rb = (b.c / pb).ln();
        let c = ps * (2.0 * rb).exp();
        sym.push(Bar {
            c,
            o: c,
            h: c * 1.01,
            l: c * 0.99,
            vwap: c,
            ..b
        });
        pb = b.c;
        ps = c;
        bench.push(b);
    }
    let mut st = SymbolState::new(&info(), &FeatureConfig::default());
    st.warm_up(&sym, &[], &bench);
    let d = &st.features().daily;
    assert!(close(d.beta60.unwrap(), 2.0, 1e-9));
    let b20 = (bench[69].c / bench[49].c).ln();
    assert!(close(d.rs20.unwrap(), d.ret_20d.unwrap() - b20, 1e-9));
    // The benchmark itself uses its own return: beta 1.
    let mut bi = info();
    bi.is_benchmark = true;
    let mut sb = SymbolState::new(&bi, &FeatureConfig::default());
    sb.warm_up(&bench, &[], &[]);
    assert!(close(sb.features().daily.beta60.unwrap(), 1.0, 1e-9));
}

#[test]
fn retention_keeps_the_configured_sessions() {
    let mut fx = fixture(70, 10);
    for (i, day) in fx.days[70..74].iter().enumerate() {
        fx.st.on_session_open(*day);
        for b in &day_bars(*day, 200 + i as u64, 20.0) {
            fx.st.on_minute(b, None, None);
        }
        fx.st.on_session_close(*day, Some(0.0));
    }
    let m1 = fx.st.bars(Timeframe::M1);
    assert_eq!(m1.len(), 10 * 570);
    assert!(m1.windows(2).all(|w| w[0].ts < w[1].ts));
    let first_day = UsEquityCalendar.trading_day_of(m1[0].ts);
    assert_eq!(first_day, fx.days[64]);
    assert_eq!(fx.st.bars(Timeframe::M5).len(), 10 * 114);
    assert_eq!(fx.st.bars(Timeframe::M15).len(), 14 * 38);
    assert_eq!(fx.st.bars(Timeframe::D1).len(), 74);
}

#[test]
fn indicator_series_align_with_bars() {
    let fx = fixture(70, 10);
    let s = fx
        .st
        .indicator_series(Timeframe::D1, IndicatorSet::parse("ema,rsi,vwap,volume").unwrap());
    let bars = fx.st.bars(Timeframe::D1);
    assert_eq!(s.ts.len(), bars.len());
    let names: Vec<&str> = s.series.iter().map(|x| x.name).collect();
    assert_eq!(names, ["ema9", "ema20", "rsi", "volume"], "no vwap on daily bars");
    let c: Vec<f64> = bars.iter().map(|b| b.c).collect();
    crate::testutil::assert_series(&s.series[0].values, &naive::ema(&c, 9), "ema9 series");
    let m5 = fx.st.indicator_series(Timeframe::M5, IndicatorSet::ALL);
    assert_eq!(m5.series.len(), 9);
    assert!(
        m5.series
            .iter()
            .all(|x| x.values.len() == fx.st.bars(Timeframe::M5).len())
    );
    assert!(IndicatorSet::parse("vwap,nope").is_err());
}
