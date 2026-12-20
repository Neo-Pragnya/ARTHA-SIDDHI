//! Golden digest of a small synthetic run: any change to the random streams, the tables or the generator
//! changes these bytes. Update the constants only together with `MARKET_MODEL_VERSION` (docs/05 §12).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use artha_core::calendar::UsEquityCalendar;
use artha_core::config::MarketConfig;
use artha_core::time::TradingDay;
use artha_market::{MarketProvider, SyntheticMarket};
use sha2::{Digest, Sha256};

const EVENTS_SHA256: &str = "f703e9ea264571db0a299dae42efc60eb2b608bc00127f689c93e0e4a3da0de7";
const WARMUP_SHA256: &str = "bd9ba9cc3fde4c605e558ef3cd52b0632d1dbd82b28b5189f87df01b71cfd609";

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
