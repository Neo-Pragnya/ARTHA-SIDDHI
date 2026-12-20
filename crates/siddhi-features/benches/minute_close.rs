//! `minute_close_200_symbols`: one regular-session minute close for 200 warmed symbols, features only.
//! Target (docs/plan WP-10): under 150 µs.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::many_single_char_names,
    missing_docs
)]

use artha_core::calendar::{Calendar, UsEquityCalendar, et_instant};
use artha_core::market::{Bar, Quote};
use artha_core::samples;
use artha_core::time::{Session, TradingDay, Ts};
use criterion::{Criterion, criterion_group, criterion_main};
use siddhi_features::{FeatureConfig, SymbolState};
use std::hint::black_box;
use std::time::{Duration, Instant};

const SYMBOLS: usize = 200;

struct Rng(u64);
impl Rng {
    fn f(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn bar(ts: Ts, prev: f64, r: &mut Rng, s: Session, scale: f64) -> Bar {
    let o = prev;
    let c = o * (1.0 + (r.f() - 0.5) * 0.006 * scale);
    let h = o.max(c) * (1.0 + r.f() * 0.002 * scale);
    let l = o.min(c) * (1.0 - r.f() * 0.002 * scale);
    Bar {
        ts,
        o,
        h,
        l,
        c,
        v: 1000.0 + r.f() * 9000.0,
        vwap: (h + l + c) / 3.0,
        n: 10,
        session: s,
    }
}

fn regular_day(day: TradingDay, r: &mut Rng, start: f64) -> Vec<Bar> {
    let open = et_instant(day, 9, 30);
    let mut prev = start;
    (0..390)
        .map(|m| {
            let b = bar(open.plus_minutes(m), prev, r, Session::Regular, 1.0);
            prev = b.c;
            b
        })
        .collect()
}

fn days(n: usize) -> Vec<TradingDay> {
    let cal = UsEquityCalendar;
    let mut d = TradingDay::from_ymd(2025, 1, 2).unwrap();
    (0..n)
        .map(|_| {
            let x = d;
            d = cal.next_trading_day(d);
            x
        })
        .collect()
}

fn setup() -> (Vec<SymbolState>, Vec<TradingDay>) {
    let ds = days(2100);
    let cfg = FeatureConfig::default();
    let states = (0..SYMBOLS)
        .map(|i| {
            let mut r = Rng(0x9E37_79B9_7F4A_7C15 ^ (i as u64 + 1));
            let mut prev = 10.0 + i as f64;
            let daily: Vec<Bar> = ds[..80]
                .iter()
                .map(|d| {
                    let b = bar(et_instant(*d, 9, 30), prev, &mut r, Session::Regular, 6.0);
                    prev = b.c;
                    b
                })
                .collect();
            let minutes: Vec<Vec<Bar>> = ds[70..80].iter().map(|d| regular_day(*d, &mut r, prev)).collect();
            let mut st = SymbolState::new(&samples::symbol_info(), &cfg);
            st.warm_up(&daily, &minutes, &[]);
            st
        })
        .collect();
    (states, ds[80..].to_vec())
}

fn bench(c: &mut Criterion) {
    let (mut states, ds) = setup();
    let mut rngs: Vec<Rng> = (0..SYMBOLS).map(|i| Rng(7 + i as u64)).collect();
    let mut day_idx = 0;
    let mut minute = 390usize;
    let mut today: Vec<Vec<Bar>> = Vec::new();
    let cum: Vec<f64> = (1..=390).map(|t| f64::from(t) / 390.0).collect();
    let quote = Quote {
        bid: 9.99,
        ask: 10.01,
        ..samples::quote()
    };
    c.bench_function("minute_close_200_symbols", |b| {
        b.iter_custom(|iters| {
            let mut total = Duration::ZERO;
            for _ in 0..iters {
                if minute == 390 {
                    // Session roll, not timed.
                    if !today.is_empty() {
                        for st in &mut states {
                            st.on_session_close(ds[day_idx], Some(0.0));
                        }
                        day_idx = (day_idx + 1) % ds.len();
                    }
                    let day = ds[day_idx];
                    today = states
                        .iter()
                        .zip(&mut rngs)
                        .map(|(st, r)| regular_day(day, r, st.features().daily.close.unwrap_or(10.0)))
                        .collect();
                    for st in &mut states {
                        st.on_session_open(day);
                        st.set_vol_context(0.02, &cum);
                    }
                    minute = 0;
                }
                let t0 = Instant::now();
                for (st, bars) in states.iter_mut().zip(&today) {
                    black_box(st.on_minute(&bars[minute], Some(&quote), Some(minute as u16)));
                }
                total += t0.elapsed();
                minute += 1;
            }
            total
        });
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
