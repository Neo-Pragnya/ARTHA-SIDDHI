//! Golden digest of a small synthetic run: any change to the random streams, the tables or the generator
//! changes these bytes. Update the constants only together with `MARKET_MODEL_VERSION` (docs/05 §12).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use artha_core::calendar::UsEquityCalendar;
use artha_core::config::MarketConfig;
use artha_core::time::TradingDay;
use artha_market::{MarketProvider, SyntheticMarket};
use sha2::{Digest, Sha256};

const EVENTS_SHA256: &str = "264a6688311331a25db23679f3c51523b48ebc5aa6781c8c05d0e544da54044a";
const WARMUP_SHA256: &str = "2fe8aa866854b45fb48b2ee0fe95b809d7e37121e434fe1084f79fd50a4286c9";

#[test]
fn small_run_matches_golden_digest() {
    let cfg = MarketConfig {
        universe_size: 30,
        warmup_days: 6,
        regime_history_days: 12,
        intraday_history_days: 2,
        ..MarketConfig::default()
    };
    let start = TradingDay::from_ymd(2026, 3, 2).unwrap();
    let mut m = SyntheticMarket::new(&cfg, 11, start, 3, &UsEquityCalendar).unwrap();
    let warm = m.warmup();
    let mut h = Sha256::new();
    while let Some(s) = m.next_session() {
        h.update(serde_json::to_vec(&s.events).unwrap());
        h.update(serde_json::to_vec(&s.truth).unwrap());
    }
    let events = hex::encode(h.finalize());
    let warmup = hex::encode(Sha256::digest(format!("{warm:?}").as_bytes()));
    println!("events {events}\nwarmup {warmup}");
    assert_eq!(events, EVENTS_SHA256);
    assert_eq!(warmup, WARMUP_SHA256);
}
