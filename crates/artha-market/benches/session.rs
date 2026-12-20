//! One session of the default 200-symbol market (budget: ≤ 40 ms in a release build, docs/05 §11).
#![allow(missing_docs)]

use artha_core::calendar::UsEquityCalendar;
use artha_core::config::MarketConfig;
use artha_core::time::TradingDay;
use artha_market::{MarketProvider, SyntheticMarket};
use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;

fn session_200_symbols(c: &mut Criterion) {
    let cfg = MarketConfig {
        warmup_days: 1,
        regime_history_days: 1,
        intraday_history_days: 0,
        ..MarketConfig::default()
    };
    let start = TradingDay::from_ymd(2026, 1, 5).unwrap_or_else(|| unreachable!());
    let mut market =
        SyntheticMarket::new(&cfg, 7, start, 20_000, &UsEquityCalendar).unwrap_or_else(|e| panic!("{e}"));
    market.warmup();
    c.bench_function("session_200_symbols", |b| {
        b.iter(|| black_box(market.next_session()));
    });
}

criterion_group!(benches, session_200_symbols);
criterion_main!(benches);
