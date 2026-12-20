//! The fill rules of docs/10 §3 as pure functions of one bar. Prices are dollars.
//!
//! `half` is half the spread of the previous minute's quote, `imp` the impact of §4 per share.
//! Comparisons allow 1e-9 dollars of floating-point noise so that tick arithmetic is exact.

use artha_core::cost::ExecConfig;
use artha_core::market::Bar;
use artha_core::money::tick_size;
use artha_core::order::OrderSide;

/// Price tolerance of every comparison, dollars.
pub const PX_EPS: f64 = 1e-9;

fn le(a: f64, b: f64) -> bool {
    a <= b + PX_EPS
}

fn ge(a: f64, b: f64) -> bool {
    a + PX_EPS >= b
}

/// One bar as an order sees it: open, high, low, close and the previous quote's half-spread.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarView {
    /// Open.
    pub o: f64,
    /// High.
    pub h: f64,
    /// Low.
    pub l: f64,
    /// Close.
    pub c: f64,
    /// Half the spread of the last quote known before the bar began, dollars.
    pub half: f64,
}

impl BarView {
    /// The view of `bar` with half-spread `half` (negative or non-finite becomes 0).
    pub fn new(bar: &Bar, half: f64) -> Self {
        let half = if half.is_finite() { half.max(0.0) } else { 0.0 };
        Self {
            o: bar.o,
            h: bar.h,
            l: bar.l,
            c: bar.c,
            half,
        }
    }

    /// `px` kept inside what the bar allows: a buy within `[l, h]`, a sell not above `h`.
    /// (A sell limit gapped through keeps its limit below the low: no improvement is credited.)
    pub fn clamp(&self, side: OrderSide, px: f64) -> f64 {
        match side {
            OrderSide::Buy => px.min(self.h).max(self.l),
            OrderSide::Sell => px.min(self.h),
        }
    }
}

/// Tolerance when placing a price on the tick, in ticks: a price within it of a tick counts as on it.
const TICK_EPS: f64 = 1e-6;

/// `px` rounded to the tick against the account (docs/10 §3): a buy up, a sell down. Applied to every fill
/// after spread and impact; a price already on the tick is unchanged. Non-finite input is returned unchanged.
pub fn to_tick(side: OrderSide, px: f64) -> f64 {
    if !px.is_finite() {
        return px;
    }
    let per_dollar = (1.0 / tick_size(px)).round();
    let ticks = px * per_dollar;
    let n = match side {
        OrderSide::Buy => (ticks - TICK_EPS).ceil(),
        OrderSide::Sell => (ticks + TICK_EPS).floor(),
    };
    n / per_dollar
}

/// Extra slippage of a stop filled inside the bar, dollars: `S × stop_slippage_bps / 1e4`.
pub fn stop_slip(stop: f64, cfg: &ExecConfig) -> f64 {
    stop * cfg.stop_slippage_bps / 1e4
}

/// §3.1 market: buy `min(h, o + half + imp)`, sell `max(l, o − half − imp)`.
pub fn market(side: OrderSide, b: &BarView, imp: f64) -> f64 {
    match side {
        OrderSide::Buy => b.h.min(b.o + b.half + imp),
        OrderSide::Sell => b.l.max(b.o - b.half - imp),
    }
}

/// §3.2 limit at `px`: marketable at the open, or traded through by a tick; a touch does not fill.
pub fn limit(side: OrderSide, px: f64, b: &BarView, imp: f64) -> Option<f64> {
    let tick = tick_size(px);
    match side {
        OrderSide::Buy => {
            if le(b.o + b.half, px) {
                Some(px.min(b.o + b.half + imp))
            } else if le(b.l, px - tick) {
                Some(px)
            } else {
                None
            }
        }
        OrderSide::Sell => (ge(b.o - b.half, px) || ge(b.h, px + tick)).then_some(px),
    }
}

/// True when a sell stop at `stop` triggers in this bar (`l ≤ S`, which includes a gap through).
pub fn stop_triggered(stop: f64, b: &BarView) -> bool {
    le(b.l, stop)
}

/// §3.3 stop-loss sell at `stop`: a gap fills at the open, a trigger inside the bar at the stop
/// less half, impact and `slip`; never above the stop, never below the low.
pub fn stop_sell(stop: f64, b: &BarView, imp: f64, slip: f64) -> Option<f64> {
    if le(b.o, stop) {
        Some(b.l.max(b.o - b.half - imp))
    } else if le(b.l, stop) {
        Some(stop_sell_inside(stop, b, imp, slip))
    } else {
        None
    }
}

/// §3.3 price of a stop triggered inside the bar: `max(l, S − half − imp − slip)` (also §3.5 rule 2).
pub fn stop_sell_inside(stop: f64, b: &BarView, imp: f64, slip: f64) -> f64 {
    b.l.max(stop - b.half - imp - slip)
}

/// Result of a stop-limit buy on one bar (§3.4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StopLimitResult {
    /// Not triggered.
    NoFill,
    /// Triggered and filled at this price.
    Fill(f64),
    /// Triggered without a fill; rests as a limit buy at its limit from the next bar.
    Rest,
}

/// §3.4 stop-limit buy, trigger `trigger`, limit `limit ≥ trigger`.
pub fn stop_limit_buy(trigger: f64, limit: f64, b: &BarView, imp: f64) -> StopLimitResult {
    if ge(b.o, trigger) {
        if le(b.o + b.half, limit) {
            StopLimitResult::Fill(limit.min(b.o + b.half + imp))
        } else {
            StopLimitResult::Rest
        }
    } else if ge(b.h, trigger) {
        let px = limit.min(trigger + b.half + imp);
        if le(px, b.h) {
            StopLimitResult::Fill(px)
        } else {
            StopLimitResult::Rest
        }
    } else {
        StopLimitResult::NoFill
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(o: f64, h: f64, l: f64, c: f64) -> BarView {
        BarView {
            o,
            h,
            l,
            c,
            half: 0.01,
        }
    }

    #[test]
    fn limit_uses_the_tick_of_its_price() {
        // Below $1 the tick is 0.0001: a trade 1 tick through fills, a touch does not.
        let b = view(0.5010, 0.5020, 0.4999, 0.5);
        assert_eq!(limit(OrderSide::Buy, 0.5000, &b, 0.0), Some(0.5));
        let touch = view(0.5010, 0.5020, 0.5000, 0.5);
        assert_eq!(limit(OrderSide::Buy, 0.5000, &touch, 0.0), None);
    }

    #[test]
    fn stop_never_above_the_stop() {
        let b = view(10.0, 10.1, 9.0, 9.5);
        let px = stop_sell(9.8, &b, 0.0, 0.0).unwrap();
        assert!(px <= 9.8);
        assert_eq!(stop_sell(9.8, &view(10.0, 10.1, 9.85, 9.9), 0.0, 0.0), None);
    }

    #[test]
    fn fills_go_to_the_tick_against_the_account() {
        assert_eq!(to_tick(OrderSide::Buy, 46.986_319_789_587_29), 46.99);
        assert_eq!(to_tick(OrderSide::Sell, 46.986_319_789_587_29), 46.98);
        assert_eq!(to_tick(OrderSide::Buy, 46.99), 46.99);
        assert_eq!(to_tick(OrderSide::Sell, 46.99), 46.99);
        assert_eq!(to_tick(OrderSide::Buy, 0.512_34), 0.5124);
        assert_eq!(to_tick(OrderSide::Sell, 0.512_34), 0.5123);
        // Floating-point noise around a tick does not move the price a whole tick.
        assert_eq!(to_tick(OrderSide::Buy, 46.99 + 1e-12), 46.99);
        assert_eq!(to_tick(OrderSide::Sell, 46.99 - 1e-12), 46.99);
    }

    #[test]
    fn view_sanitises_half() {
        let bar = artha_core::market::Bar {
            o: 1.0,
            h: 1.0,
            l: 1.0,
            c: 1.0,
            ..sample_bar()
        };
        assert_eq!(BarView::new(&bar, f64::NAN).half, 0.0);
        assert_eq!(BarView::new(&bar, -1.0).half, 0.0);
    }

    fn sample_bar() -> Bar {
        Bar {
            ts: artha_core::time::Ts(0),
            o: 1.0,
            h: 1.0,
            l: 1.0,
            c: 1.0,
            v: 0.0,
            vwap: 1.0,
            n: 0,
            session: artha_core::time::Session::Regular,
        }
    }
}
