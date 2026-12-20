//! Builders shared by the integration tests.
#![allow(dead_code)]

use artha_core::prelude::*;
use artha_core::samples;
use artha_portfolio::{Buckets, Liquidity, PortfolioView};

/// Default policy.
pub fn policy() -> Policy {
    Policy::default()
}

/// A limit-entry plan at `e` with stop `e − r`, first target `target`, conservative probability `p_lo`.
pub fn plan(id: u64, symbol: u32, e: f64, r: f64, target: f64, p_lo: f64) -> TradePlan {
    let mut p = samples::plan();
    p.id = PlanId(id);
    p.symbol = SymbolId(symbol);
    p.entry = EntrySpec::Limit { px: e };
    p.ref_px = e;
    p.stop_px = e - r;
    p.r_per_share = r;
    p.est_cost_per_share = 0.02;
    p.targets = vec![Target {
        px: target,
        frac: 1.0,
    }];
    p.outcome.p_target.lo = p_lo;
    p.outcome.p_target.p = p_lo;
    p.status = PlanStatus::Proposed;
    p
}

/// Liquidity with ample volume.
pub fn liq(symbol: u32) -> Liquidity {
    Liquidity {
        symbol: SymbolId(symbol),
        adv20: 1_000_000.0,
        avg_minute_volume: 10_000.0,
        ask: Some(20.0),
    }
}

/// Bucket states of the default policy for `equity` at open.
pub fn buckets(equity: f64) -> Vec<BucketState> {
    Buckets::open_session(&policy(), Money::from_dollars(equity))
        .states()
        .to_vec()
}

/// A flat view: all cash settled, no positions, equity = equity at open = peak.
pub fn view(cash: f64, equity: f64, buckets: &[BucketState]) -> PortfolioView<'_> {
    PortfolioView {
        as_of: samples::ts(),
        cash: CashState {
            settled: Money::from_dollars(cash),
            unsettled: Money::ZERO,
            reserved: Money::ZERO,
        },
        equity: Money::from_dollars(equity),
        equity_at_open: Money::from_dollars(equity),
        peak_equity: Money::from_dollars(equity),
        positions: &[],
        working: &[],
        buckets,
    }
}

/// An order intent.
pub fn intent(
    id: u64,
    symbol: u32,
    side: OrderSide,
    qty: i64,
    kind: OrderKind,
    role: OrderRole,
) -> OrderIntent {
    let mut i = samples::intent();
    i.id = IntentId(id);
    i.key = format!("run_test:{id}");
    i.symbol = SymbolId(symbol);
    i.side = side;
    i.qty = qty;
    i.kind = kind;
    i.role = role;
    i.parent = None;
    i.oco = None;
    i
}

/// A fill of `intent`.
pub fn fill(id: u64, intent: &OrderIntent, qty: i64, px: f64, fees: f64, ts: Ts) -> Fill {
    Fill {
        id: FillId(id),
        order: OrderId(intent.id.0),
        symbol: intent.symbol,
        side: intent.side,
        qty,
        px,
        fees: Money::from_dollars(fees),
        ts,
        ref_px: px,
        slippage_bps: 0.0,
    }
}

/// The sample trading day and the next one.
pub fn days() -> (TradingDay, TradingDay) {
    let d = samples::day();
    (d, UsEquityCalendar.next_trading_day(d))
}
