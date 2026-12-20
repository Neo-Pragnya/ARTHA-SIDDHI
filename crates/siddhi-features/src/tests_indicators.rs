//! Hand-computed golden values and edge cases (zero volume, zero range, gaps, constant price).

use crate::tests_props::check_all;
use crate::testutil::{Draw, assert_series, bars_from_draws, close, make_bar, random_bars};
use crate::*;
use artha_core::market::Bar;
use artha_core::time::{MINUTE_MS, Session, Timeframe, Ts};
use std::f64::consts::LN_2;

fn bar(o: f64, h: f64, l: f64, c: f64) -> Bar {
    Bar {
        o,
        h,
        l,
        c,
        vwap: (h + l) / 2.0,
        ..artha_core::samples::bar()
    }
}

fn s(xs: &[f64]) -> Vec<Option<f64>> {
    xs.iter().map(|x| Some(*x)).collect()
}

#[test]
fn golden_averages() {
    let xs = [1.0, 2.0, 3.0, 4.0, 5.0];
    assert_series(
        &batch(Sma::new(3), &xs),
        &[None, None, Some(2.0), Some(3.0), Some(4.0)],
        "sma",
    );
    assert_series(
        &batch(Ema::new(3), &xs),
        &[None, None, Some(2.0), Some(3.0), Some(4.0)],
        "ema",
    );
    let w = batch(Wilder::new(3), &xs);
    assert_series(
        &w,
        &[
            None,
            None,
            Some(2.0),
            Some(8.0 / 3.0),
            Some(8.0 / 3.0 + (5.0 - 8.0 / 3.0) / 3.0),
        ],
        "wilder",
    );
    assert_series(
        &batch(RollingStd::new(3), &xs),
        &[None, None, Some(1.0), Some(1.0), Some(1.0)],
        "std",
    );
    assert_series(
        &batch(RollingMedian::new(4), &[4.0, 1.0, 3.0, 2.0, 10.0]),
        &[None, None, None, Some(2.5), Some(2.5)],
        "median",
    );
    // previous 3 = [1,2,3]: mean 2, sd 1 → (10 − 2)/1
    assert_series(
        &batch(ZScore::new(3), &[1.0, 2.0, 3.0, 10.0]),
        &[None, None, None, Some(8.0)],
        "z",
    );
    // previous 3 = [1,2,4]: median 2, |dev| = [1,0,2] → MAD 1
    let rz = batch(RobustZ::new(3), &[1.0, 2.0, 4.0, 5.0]);
    assert!(close(rz[3].unwrap(), 3.0 / 1.4826, 1e-12));
}

#[test]
fn golden_rsi_tr_atr() {
    // changes +1, −1, +1: seed gain 0.5, loss 0.5 → 50; then gain 0.75, loss 0.25 → 75
    assert_series(
        &batch(Rsi::new(2), &[1.0, 2.0, 1.0, 2.0]),
        &[None, None, Some(50.0), Some(75.0)],
        "rsi",
    );
    let bars = [
        bar(10.0, 11.0, 9.0, 10.5),
        bar(12.0, 13.0, 11.5, 12.5),
        bar(12.0, 12.2, 9.5, 10.0),
    ];
    assert_series(&batch(TrueRange::new(), &bars), &s(&[2.0, 2.5, 3.0]), "tr");
    assert_series(
        &batch(Atr::new(2), &bars),
        &[None, Some(2.25), Some(2.625)],
        "atr",
    );
    // +DM: 2.0 then 0; −DM: 0 then 2.0 (bars above)
    let a = batch(Adx::new(1), &bars);
    let a1 = a[1].unwrap();
    assert!(close(a1.plus_di, 100.0 * 2.0 / 2.5, 1e-12) && a1.minus_di == 0.0 && close(a1.adx, 100.0, 1e-12));
}

#[test]
fn golden_volatility() {
    let b = bar(1.0, 2.0, 1.0, 1.5);
    let p = batch(HvParkinson::new(1), &[b])[0].unwrap();
    assert!(close(p, (LN_2 / 4.0 * 252.0).sqrt(), 1e-12));
    let gk = batch(HvGarmanKlass::new(1), &[b])[0].unwrap();
    let want = 0.5 * LN_2 * LN_2 - (2.0 * LN_2 - 1.0) * 1.5f64.ln().powi(2);
    assert!(close(gk, (want * 252.0).sqrt(), 1e-12));
    let rs = batch(HvRogersSatchell::new(1), &[b])[0].unwrap();
    let want = (2.0f64 / 1.5).ln() * 2.0f64.ln() + (1.0f64 / 1.5).ln() * 0.0;
    assert!(close(rs, (want * 252.0).sqrt(), 1e-12));
    // EWMA seeded with the sample variance of [0.01, −0.01] = 2e-4, then 0.94·2e-4 + 0.06·0.02²
    let e = batch(EwmaVar::with_seed(0.94, 2), &[0.01, -0.01, 0.02]);
    assert!(e[0].is_none() && close(e[1].unwrap(), 2e-4, 1e-12));
    assert!(close(e[2].unwrap(), 0.94 * 2e-4 + 0.06 * 4e-4, 1e-12));
    // Realised variance: ln(1.01)² from the open, then ln(0.99/1.01)²
    let bars = [bar(1.0, 1.02, 1.0, 1.01), bar(1.01, 1.01, 0.98, 0.99)];
    let rv = batch(RealizedVar::new(), &bars);
    assert!(close(
        rv[1].unwrap(),
        1.01f64.ln().powi(2) + (0.99f64 / 1.01).ln().powi(2),
        1e-12
    ));
}

#[test]
fn golden_efficiency_and_pivots() {
    assert_series(
        &batch(EfficiencyRatio::new(3), &[1.0, 2.0, 1.0, 3.0]),
        &[None, None, None, Some(0.5)],
        "er",
    );
    let highs = [1.0, 2.0, 5.0, 2.0, 1.0];
    let bars: Vec<Bar> = highs.iter().map(|h| bar(0.5, *h, 0.4, 0.5)).collect();
    let p = batch(Pivots::new(2), &bars);
    assert_eq!(p[4].unwrap().high, Some(5.0));
    assert_eq!(p[4].unwrap().low, None);
}

#[test]
fn opening_range_fixes_after_window() {
    let mut or = OpeningRange::new(3);
    assert_eq!(or.update(&(0, bar(10.0, 11.0, 9.0, 10.0))), None);
    assert_eq!(or.update(&(1, bar(10.0, 12.0, 9.5, 10.0))), None);
    assert_eq!(or.update(&(2, bar(10.0, 10.5, 8.0, 10.0))), Some((12.0, 8.0)));
    assert_eq!(or.update(&(3, bar(10.0, 20.0, 1.0, 10.0))), Some((12.0, 8.0)));
    // Missing last window minute: fixed by the first later bar, which is not included.
    let mut or = OpeningRange::new(3);
    or.update(&(0, bar(10.0, 11.0, 9.0, 10.0)));
    assert_eq!(or.update(&(4, bar(10.0, 30.0, 1.0, 10.0))), Some((11.0, 9.0)));
}

#[test]
fn rvol_tod_matches_profile_mean() {
    let mut r = RvolTod::new(2);
    // Two sessions: cumulative at minute 1 = 30 and 50 → mean 40.
    for vols in [[10.0, 20.0, 5.0], [20.0, 30.0, 5.0]] {
        for (m, v) in vols.iter().enumerate() {
            assert_eq!(r.update(&(m as u16, *v)), None);
        }
        r.end_session();
    }
    assert!(close(r.update(&(0, 30.0)).unwrap(), 30.0 / 15.0, 1e-12));
    // Minute 1 missing today: minute 2 carries 30 forward, + 10 = 40 vs mean (35 + 55)/2.
    assert!(close(r.update(&(2, 10.0)).unwrap(), 40.0 / 45.0, 1e-12));
    r.end_session();
    // Third session evicts the first: minute 0 mean = (20 + 30)/2.
    assert!(close(r.update(&(0, 25.0)).unwrap(), 1.0, 1e-12));
}

#[test]
fn aggregator_emits_on_boundary_and_matches_naive() {
    let bars = random_bars(7, 37);
    // Align the first bar to a 5-minute boundary.
    let base = bars[0].ts.0.div_euclid(5 * MINUTE_MS) * 5 * MINUTE_MS;
    let bars: Vec<Bar> = bars
        .iter()
        .enumerate()
        .map(|(i, b)| Bar {
            ts: Ts(base + i as i64 * MINUTE_MS),
            ..*b
        })
        .collect();
    let mut agg = Aggregator::new(Timeframe::M5);
    let mut out = Vec::new();
    for (i, b) in bars.iter().enumerate() {
        let e = agg.update(b);
        assert_eq!(
            e.is_some(),
            i % 5 == 4,
            "emits only when minute {i} closes a bucket"
        );
        out.extend(e.iter().flat_map(Emitted::iter));
    }
    out.extend(agg.flush());
    assert_eq!(out.len(), 8);
    for (k, a) in out.iter().enumerate() {
        let g = &bars[k * 5..(k * 5 + 5).min(bars.len())];
        assert_eq!(a.ts.0, base + k as i64 * 5 * MINUTE_MS);
        assert_eq!((a.o, a.c), (g[0].o, g[g.len() - 1].c));
        assert_eq!(a.h, g.iter().map(|b| b.h).fold(f64::MIN, f64::max));
        assert_eq!(a.l, g.iter().map(|b| b.l).fold(f64::MAX, f64::min));
        let v: f64 = g.iter().map(|b| b.v).sum();
        assert!(close(a.v, v, 1e-12));
        if v > 0.0 {
            assert!(close(
                a.vwap,
                g.iter().map(|b| b.vwap * b.v).sum::<f64>() / v,
                1e-12
            ));
        }
        assert!(a.is_valid());
    }
}

#[test]
fn aggregator_handles_missing_minutes_and_sessions() {
    let base = 1_700_000_100_000_i64.div_euclid(5 * MINUTE_MS) * 5 * MINUTE_MS;
    let mk = |m: i64, s: Session| Bar {
        ts: Ts(base + m * MINUTE_MS),
        session: s,
        ..artha_core::samples::bar()
    };
    let mut agg = Aggregator::new(Timeframe::M5);
    assert!(agg.update(&mk(0, Session::Regular)).is_none());
    assert!(agg.update(&mk(2, Session::Regular)).is_none());
    // Minute 9 closes the second bucket; the first (missing minute 4) is emitted late.
    let e = agg.update(&mk(9, Session::Regular)).unwrap();
    assert_eq!(e.late.unwrap().ts.0, base);
    assert_eq!(e.closed.unwrap().ts.0, base + 5 * MINUTE_MS);
    // A session change closes the bucket in progress.
    agg.update(&mk(10, Session::Regular));
    let e = agg.update(&mk(11, Session::Post)).unwrap();
    assert_eq!(e.late.unwrap().session, Session::Regular);
    assert!(agg.pending().is_some());
    // Daily: regular bars only, emitted at flush.
    let mut d = Aggregator::new(Timeframe::D1);
    assert!(d.update(&mk(0, Session::Regular)).is_none());
    assert!(d.update(&mk(1, Session::Regular)).is_none());
    let day = d.flush().unwrap();
    assert_eq!((day.ts.0, day.v), (base, 2000.0));
}

#[test]
fn edge_constant_price() {
    let draws = vec![
        Draw {
            ret: 0.0,
            gap: 0.0,
            up: 0.0,
            dn: 0.0,
            vol: 1000.0,
            zero: false
        };
        80
    ];
    let bars = bars_from_draws(10.0, &draws);
    check_all(&bars);
    let c: Vec<f64> = bars.iter().map(|b| b.c).collect();
    assert_eq!(batch(RollingStd::new(10), &c)[79], Some(0.0));
    assert_eq!(batch(ZScore::new(10), &c)[79], None);
    assert_eq!(batch(RobustZ::new(10), &c)[79], None);
    assert_eq!(batch(Rsi::new(14), &c)[79], Some(50.0));
    assert_eq!(batch(EfficiencyRatio::new(30), &c)[79], None);
    assert_eq!(batch(Atr::new(14), &bars)[79], Some(0.0));
    let a = batch(Adx::new(14), &bars)[79].unwrap();
    assert_eq!((a.adx, a.plus_di, a.minus_di), (0.0, 0.0, 0.0));
    let b = batch(Bollinger::new(20, 2.0), &c)[79].unwrap();
    assert_eq!((b.pctb, b.bandwidth), (None, Some(0.0)));
    assert_eq!(batch(HvYangZhang::new(20), &bars)[79], Some(0.0));
    assert_eq!(batch(Pivots::new(3), &bars)[79].unwrap(), PivotOut::default());
}

#[test]
fn edge_zero_volume_and_zero_range() {
    let flat = Draw {
        ret: 0.0,
        gap: 0.0,
        up: 0.0,
        dn: 0.0,
        vol: 0.0,
        zero: true,
    };
    let mut draws = vec![
        Draw {
            ret: 0.01,
            gap: 0.0,
            up: 0.005,
            dn: 0.005,
            vol: 500.0,
            zero: false
        };
        30
    ];
    draws.extend(vec![flat; 30]);
    let bars = bars_from_draws(20.0, &draws);
    check_all(&bars);
    assert!(bars.iter().all(Bar::is_valid));
    // No-trade bars leave VWAP unchanged and contribute nothing to volume.
    let v = batch(SessionVwap::new(), &bars);
    assert_eq!(v[29], v[59]);
    let mut vw = SessionVwap::new();
    assert_eq!(vw.update(&bars[30]), None);
    // Zero-range bars: Parkinson is zero over an all-flat window.
    assert_eq!(batch(HvParkinson::new(20), &bars)[59], Some(0.0));
}

#[test]
fn edge_gaps() {
    let mut draws = vec![
        Draw {
            ret: 0.002,
            gap: 0.0,
            up: 0.001,
            dn: 0.001,
            vol: 100.0,
            zero: false
        };
        40
    ];
    draws[25].gap = 0.2;
    draws[33].gap = -0.15;
    let bars = bars_from_draws(5.0, &draws);
    check_all(&bars);
    // The true range spans the gap.
    let tr = batch(TrueRange::new(), &bars);
    assert!(tr[25].unwrap() >= bars[25].l - bars[24].c);
    let one = make_bar(Ts(0), 10.0, draws[0], Session::Regular);
    assert!(one.is_valid());
}

#[test]
fn reset_returns_to_fresh_state() {
    let bars = random_bars(3, 60);
    let mut a = Adx::new(5);
    let first = crate::batch(a.clone(), &bars);
    for b in &bars {
        a.update(b);
    }
    a.reset();
    let again: Vec<_> = bars.iter().map(|b| a.update(b)).collect();
    assert_eq!(first, again);
    assert_eq!(Adx::new(14).warmup(), 28);
    assert_eq!(Macd::default().warmup(), 34);
    assert_eq!(HvYangZhang::new(20).warmup(), 21);
}
