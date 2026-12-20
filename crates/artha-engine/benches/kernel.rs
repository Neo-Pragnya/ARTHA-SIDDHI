//! Kernel benchmarks against docs/02 §10, on the synthetic market:
//! `minute_close_features_200` (one regular minute close with no scan, 200 symbols; budget ≤ 150 µs) and
//! `minute_close_scan_200` (one minute close with a focused scan; budget ≤ 5 ms).
//! The 200 × 60 backtest budget is measured by `examples/backtest_budget.rs`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::events::InputEvent;
use artha_core::ids::RunId;
use artha_core::run::RunConfig;
use artha_engine::{Kernel, market_for};
use artha_market::MarketProvider;
use criterion::{Criterion, criterion_group, criterion_main};
use std::time::{Duration, Instant};

const SYMBOLS: u32 = 200;

fn config() -> RunConfig {
    let mut cfg = artha_core::samples::run_config();
    cfg.id = RunId::from_u64(7);
    cfg.seed = 7;
    cfg.market.universe_size = SYMBOLS;
    cfg.sessions = 2;
    cfg.with_hash().unwrap()
}

/// A warmed kernel and the input events of its sessions; rebuilt (untimed) when exhausted.
struct Feed {
    cfg: RunConfig,
    kernel: Kernel,
    events: Vec<InputEvent>,
    next: usize,
    out: Vec<artha_core::events::OutputEvent>,
}

impl Feed {
    fn new(cfg: &RunConfig) -> Self {
        let mut market = market_for(cfg).unwrap();
        let universe = market.universe().clone();
        let warm = market.warmup();
        let kernel = Kernel::new(cfg.clone(), universe, warm).unwrap();
        let mut events = Vec::new();
        while let Some(s) = market.next_session() {
            events.extend(s.events);
        }
        Self {
            cfg: cfg.clone(),
            kernel,
            events,
            next: 0,
            out: Vec::new(),
        }
    }

    /// Steps until a minute close of the wanted kind (scan or not) has been timed; returns its time.
    fn timed(&mut self, scan: bool) -> Duration {
        loop {
            if self.next == self.events.len() {
                *self = Self::new(&self.cfg);
            }
            let ev = &self.events[self.next];
            self.next += 1;
            self.out.clear();
            let start = Instant::now();
            self.kernel.step(ev, &mut self.out);
            let took = start.elapsed();
            if let InputEvent::MinuteClose { ts, .. } = ev {
                let v = self.kernel.view();
                let regular = v
                    .day()
                    .is_some_and(|d| *ts > UsEquityCalendar.session_bounds(d).open);
                let was_scan = v.last_scan() == Some(*ts);
                if regular && was_scan == scan {
                    return took;
                }
            }
        }
    }
}

fn bench(c: &mut Criterion) {
    let cfg = config();
    let mut feed = Feed::new(&cfg);
    let mut g = c.benchmark_group("kernel");
    g.sample_size(30).measurement_time(Duration::from_secs(10));
    g.bench_function("minute_close_features_200", |b| {
        b.iter_custom(|iters| (0..iters).map(|_| feed.timed(false)).sum());
    });
    g.bench_function("minute_close_scan_200", |b| {
        b.iter_custom(|iters| (0..iters).map(|_| feed.timed(true)).sum());
    });
    g.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
