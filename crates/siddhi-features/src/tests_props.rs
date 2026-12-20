//! Streaming = naive for every indicator: on seeded random bars and as property tests (docs/06 §2).

use crate::naive;
use crate::testutil::{Draw, assert_series, bars_from_draws, random_bars};
use crate::*;
use artha_core::market::Bar;
use proptest::prelude::*;

fn opt<T: Copy, F: Fn(T) -> f64>(v: &[Option<T>], f: F) -> Vec<Option<f64>> {
    v.iter().map(|x| x.map(&f)).collect()
}

/// Compares every indicator's stream with its naive reference on `bars`.
pub fn check_all(bars: &[Bar]) {
    let c: Vec<f64> = bars.iter().map(|b| b.c).collect();
    let rets: Vec<f64> = c.windows(2).map(|w| (w[1] / w[0]).ln()).collect();

    assert_series(&batch(Sma::new(7), &c), &naive::sma(&c, 7), "sma");
    assert_series(&batch(Ema::new(9), &c), &naive::ema(&c, 9), "ema");
    assert_series(&batch(Wilder::new(14), &c), &naive::wilder(&c, 14), "wilder");
    assert_series(
        &batch(RollingStd::new(10), &c),
        &naive::rstd(&c, 10),
        "rolling_std",
    );
    let mm = batch(RollingMinMax::new(8), &c);
    assert_series(&opt(&mm, |x| x.0), &naive::rmin(&c, 8), "rolling_min");
    assert_series(&opt(&mm, |x| x.1), &naive::rmax(&c, 8), "rolling_max");
    assert_series(
        &batch(RollingMedian::new(9), &c),
        &naive::rmedian(&c, 9),
        "median_odd",
    );
    assert_series(
        &batch(RollingMedian::new(6), &c),
        &naive::rmedian(&c, 6),
        "median_even",
    );
    assert_series(&batch(ZScore::new(12), &c), &naive::zscore(&c, 12), "zscore");
    assert_series(&batch(RobustZ::new(11), &c), &naive::robustz(&c, 11), "robust_z");

    let tr: Vec<Option<f64>> = crate::testutil::naive_tr(bars).into_iter().map(Some).collect();
    assert_series(&batch(TrueRange::new(), bars), &tr, "true_range");
    assert_series(&batch(Atr::new(14), bars), &naive::atr(bars, 14), "atr");
    assert_series(&batch(Rsi::new(14), &c), &naive::rsi(&c, 14), "rsi");
    let m = batch(Macd::default(), &c);
    let nm = naive::macd(&c, 12, 26, 9);
    assert_series(&opt(&m, |x| x.macd), &opt(&nm, |x| x.0), "macd");
    assert_series(&opt(&m, |x| x.signal), &opt(&nm, |x| x.1), "macd_signal");
    assert_series(&opt(&m, |x| x.hist), &opt(&nm, |x| x.2), "macd_hist");
    let a = batch(Adx::new(14), bars);
    let na = naive::adx(bars, 14);
    assert_series(&opt(&a, |x| x.adx), &opt(&na, |x| x.0), "adx");
    assert_series(&opt(&a, |x| x.plus_di), &opt(&na, |x| x.1), "plus_di");
    assert_series(&opt(&a, |x| x.minus_di), &opt(&na, |x| x.2), "minus_di");
    assert_series(
        &batch(EfficiencyRatio::new(30), &c),
        &naive::er(&c, 30),
        "efficiency",
    );

    let bb = batch(Bollinger::new(20, 2.0), &c);
    let nb = naive::bollinger(&c, 20, 2.0);
    assert_series(&opt(&bb, |x| x.mid), &opt(&nb, |x| x.0), "bb_mid");
    assert_series(&opt(&bb, |x| x.upper), &opt(&nb, |x| x.1), "bb_upper");
    assert_series(&opt(&bb, |x| x.lower), &opt(&nb, |x| x.2), "bb_lower");
    let pctb: Vec<_> = bb.iter().map(|x| x.and_then(|x| x.pctb)).collect();
    let npctb: Vec<_> = nb.iter().map(|x| x.and_then(|x| x.3)).collect();
    // %B divides by the band width: compare where the width is not vanishingly small.
    for (i, (g, w)) in pctb.iter().zip(&npctb).enumerate() {
        if let (Some(g), Some(w)) = (g, w)
            && nb[i].is_some_and(|b| (b.1 - b.2) > 1e-6 * b.0)
        {
            assert!(crate::testutil::close(*g, *w, 1e-7), "pctb[{i}] {g} {w}");
        }
    }
    let bw: Vec<_> = bb.iter().map(|x| x.and_then(|x| x.bandwidth)).collect();
    let nbw: Vec<_> = nb.iter().map(|x| x.and_then(|x| x.4)).collect();
    for (i, (g, w)) in bw.iter().zip(&nbw).enumerate() {
        match (g, w) {
            (Some(g), Some(w)) => assert!((g - w).abs() < 1e-9 * w.abs().max(1e-6), "bandwidth[{i}] {g} {w}"),
            (None, None) => {}
            _ => panic!("bandwidth[{i}] {g:?} {w:?}"),
        }
    }
    let k = batch(Keltner::new(20, 1.5), bars);
    let nk = naive::keltner(bars, 20, 1.5);
    assert_series(&opt(&k, |x| x.mid), &opt(&nk, |x| x.0), "kc_mid");
    assert_series(&opt(&k, |x| x.upper), &opt(&nk, |x| x.1), "kc_upper");
    assert_series(&opt(&k, |x| x.lower), &opt(&nk, |x| x.2), "kc_lower");
    let sq = batch(Squeeze::default(), bars);
    let nsq = naive::squeeze(bars);
    assert_eq!(sq.len(), nsq.len());
    for (i, (g, w)) in sq.iter().zip(&nsq).enumerate() {
        // A tie at the 1e-12 level could flip; only compare clear cases.
        let clear = nb[i].zip(nk[i]).is_none_or(|(b, k)| {
            (b.1 - k.1).abs() > 1e-9 * k.1.abs() && (b.2 - k.2).abs() > 1e-9 * k.2.abs()
        });
        if clear {
            assert_eq!(g, w, "squeeze[{i}]");
        }
    }
    let d = batch(Donchian::new(20), bars);
    let hs: Vec<f64> = bars.iter().map(|b| b.h).collect();
    let ls: Vec<f64> = bars.iter().map(|b| b.l).collect();
    assert_series(&opt(&d, |x| x.high), &naive::rmax(&hs, 20), "donchian_high");
    assert_series(&opt(&d, |x| x.low), &naive::rmin(&ls, 20), "donchian_low");

    assert_series(&batch(HvCloseClose::new(20), &c), &naive::hv_cc(&c, 20), "hv_cc");
    assert_series(
        &batch(HvParkinson::new(20), bars),
        &naive::parkinson(bars, 20),
        "parkinson",
    );
    assert_series(
        &batch(HvGarmanKlass::new(20), bars),
        &naive::garman_klass(bars, 20),
        "garman_klass",
    );
    assert_series(
        &batch(HvRogersSatchell::new(20), bars),
        &naive::rogers_satchell(bars, 20),
        "rogers_satchell",
    );
    assert_series(
        &batch(HvYangZhang::new(20), bars),
        &naive::yang_zhang(bars, 20),
        "yang_zhang",
    );
    assert_series(
        &batch(EwmaVar::new(0.94), &rets),
        &naive::ewma(&rets, 0.94, 20),
        "ewma_var",
    );
    assert_series(
        &batch(RealizedVar::new(), bars),
        &naive::realized(bars),
        "realized_var",
    );
    assert_series(
        &batch(SessionVwap::new(), bars),
        &naive::vwap(bars),
        "session_vwap",
    );

    let p = batch(Pivots::new(3), bars);
    let np = naive::pivots(bars, 3);
    for (i, (g, w)) in p.iter().zip(&np).enumerate() {
        assert_eq!(g.map(|x| (x.high, x.low)), *w, "pivots[{i}]");
    }
}

#[test]
fn streaming_equals_naive_on_seeded_bars() {
    for seed in 1..=12 {
        check_all(&random_bars(seed, 260));
    }
}

fn draw() -> impl Strategy<Value = Draw> {
    (
        -0.05f64..0.05,
        -0.05f64..0.05,
        0.0f64..0.02,
        0.0f64..0.02,
        0.0f64..50_000.0,
        0u8..20,
    )
        .prop_map(|(ret, gap, up, dn, vol, kind)| {
            let mut d = Draw {
                ret,
                gap: if kind == 1 { gap } else { 0.0 },
                up,
                dn,
                vol,
                zero: kind == 0,
            };
            if kind == 2 {
                (d.ret, d.up, d.dn) = (0.0, 0.0, 0.0);
            }
            d
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(std::env::var("PROPTEST_CASES").ok().and_then(|s| s.parse().ok()).unwrap_or(48)))]

    #[test]
    fn prop_streaming_equals_naive(start in 1.0f64..200.0, draws in prop::collection::vec(draw(), 1..140)) {
        check_all(&bars_from_draws(start, &draws));
    }
}
