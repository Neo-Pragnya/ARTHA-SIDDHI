//! Builders shared by the integration tests.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use artha_core::calendar::{Calendar, UsEquityCalendar, et_instant};
use artha_core::inference::PatternKind;
use artha_core::money::Money;
use artha_core::plan::{StrategyRef, TradePlan};
use artha_core::samples;
use artha_core::time::TradingDay;
use artha_core::trade::{ExitReason, PlanResolution, ShadowOutcome, Trade};

/// The `i`-th trading day from Monday 6 January 2025.
pub fn day(i: usize) -> TradingDay {
    let mut d = TradingDay::from_ymd(2025, 1, 6).unwrap();
    for _ in 0..i {
        d = UsEquityCalendar.next_trading_day(d);
    }
    d
}

/// A trade exiting at 11:00 ET on `d` with net result `net` dollars, `r`, $1 fees and `hold` minutes.
pub fn trade_on(d: TradingDay, net: f64, r: f64, hold: u32) -> Trade {
    Trade {
        entry_ts: et_instant(d, 10, 0),
        exit_ts: et_instant(d, 11, 0),
        net: Money::from_dollars(net),
        fees: Money::from_dollars(1.0),
        gross: Money::from_dollars(net + 1.0),
        r,
        hold_min: hold,
        hit_target: r > 0.0,
        exit_reason: if r > 0.0 {
            ExitReason::Target
        } else {
            ExitReason::Stop
        },
        slip_entry_bps: 4.0,
        slip_exit_bps: 2.0,
        p_target: Some(0.5),
        ..samples::trade()
    }
}

/// Same, with a strategy id.
pub fn trade_strategy(d: TradingDay, net: f64, r: f64, id: &str) -> Trade {
    Trade {
        strategy: Some(StrategyRef {
            id: id.into(),
            version: 1,
        }),
        ..trade_on(d, net, r, 30)
    }
}

/// A plan of strategy `id` stating `p` with the given shadow outcome.
pub fn resolved(id: &str, p: f64, outcome: ShadowOutcome) -> (TradePlan, PlanResolution) {
    let mut plan = samples::plan();
    plan.strategy.id = id.into();
    plan.outcome.p_target.p = p;
    let res = PlanResolution {
        outcome,
        r: match outcome {
            ShadowOutcome::Target => 2.0,
            ShadowOutcome::Stop => -1.0,
            _ => 0.0,
        },
        ..samples::resolution()
    };
    (plan, res)
}

/// Intraday day types cycled by index.
pub fn intraday(i: usize) -> PatternKind {
    PatternKind::INTRADAY[i % 5]
}

/// Episodes cycled by index.
pub fn multiday(i: usize) -> PatternKind {
    PatternKind::MULTIDAY[i % 6]
}
