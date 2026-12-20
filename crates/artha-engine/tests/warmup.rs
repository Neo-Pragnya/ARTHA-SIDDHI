//! The streamed warm-up (docs/02 §10, WP-44): building the kernel while the market streams its
//! warm-up sessions, dropping each session's minute bars at once, gives the same kernel as building
//! it on the whole warm-up held in memory. Results are on a synthetic market.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use artha_core::events::OutputEvent;
use artha_core::run::RunConfig;
use artha_engine::{Kernel, hash_events, market_for};
use artha_market::MarketProvider;

/// Every output of `sessions` sessions stepped through `k`.
fn outputs(mut k: Kernel, market: &mut artha_market::SyntheticMarket, sessions: u32) -> Vec<OutputEvent> {
    let mut out = Vec::new();
    for _ in 0..sessions {
        let s = market.next_session().expect("session");
        for ev in &s.events {
            k.step(ev, &mut out);
        }
    }
    out
}

fn both(cfg: &RunConfig) -> (String, String, usize) {
    let sessions = cfg.burn_in_sessions + cfg.sessions;
    let mut m1 = market_for(cfg).expect("market");
    let warm = m1.warmup();
    assert!(
        warm.minute.iter().any(|d| !d.is_empty()),
        "the plain warm-up keeps minute bars"
    );
    let k1 = Kernel::new(cfg.clone(), m1.universe().clone(), warm).expect("kernel");
    let a = outputs(k1, &mut m1, sessions);
    let mut m2 = market_for(cfg).expect("market");
    let u = m2.universe().clone();
    let k2 = Kernel::from_streamed_warmup(cfg.clone(), u, |sink| m2.warmup_streamed(sink)).expect("kernel");
    let b = outputs(k2, &mut m2, sessions);
    (hash_events(&a), hash_events(&b), a.len())
}

#[test]
fn streamed_warm_up_gives_the_same_output_as_the_whole_warm_up() {
    for cfg in [
        common::forced_trend_config(7, 30, 2),
        common::with_burn_in(common::config(11, 40, 2), 1),
    ] {
        let (a, b, n) = both(&cfg);
        assert!(n > 0);
        assert_eq!(a, b, "seed {}", cfg.seed);
    }
}
