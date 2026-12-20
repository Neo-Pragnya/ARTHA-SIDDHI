//! Allocation across the proposals of one scan (docs/09 §4.2).

use crate::sizing::{Budget, Liquidity, Stop, size_with};
use crate::view::PortfolioView;
use artha_core::config::Policy;
use artha_core::money::Money;
use artha_core::plan::{PlanStatus, TradePlan};
use artha_core::risk::{AllocationDecision, SizingBound};
use artha_core::time::Ts;

/// Ranking utility: `exp_r_net_lo`, with `NaN` ranked last.
fn utility(p: &TradePlan) -> f64 {
    let u = p.outcome.exp_r_net_lo;
    if u.is_nan() { f64::NEG_INFINITY } else { u }
}

/// Sizes every `Proposed` plan in utility order against the portfolio as it would be after the
/// plans already funded in this pass (docs/09 §4.2). Plans in any other status are skipped
/// (hysteresis: approved and working plans are not resized).
///
/// Order: `exp_r_net_lo` descending, ties by plan id; `rank` is the 1-based position. Cash, bucket
/// room, open risk and position slots are consumed as plans are funded. Once `max_open_positions`
/// is reached (binding `Slots`) or the open-risk budget is exhausted (binding `Risk`), every later
/// plan gets `qty = 0` with that bound. `liq` is matched by symbol (first match); a plan without
/// liquidity data gets a zero liquidity bound. The result does not depend on the input order.
pub fn allocate(
    plans: &[&TradePlan],
    pf: &PortfolioView<'_>,
    liq: &[Liquidity],
    policy: &Policy,
    as_of: Ts,
) -> Vec<AllocationDecision> {
    let mut order: Vec<&TradePlan> = plans
        .iter()
        .copied()
        .filter(|p| p.status == PlanStatus::Proposed)
        .collect();
    order.sort_by(|a, b| utility(b).total_cmp(&utility(a)).then(a.id.cmp(&b.id)));
    order.dedup_by_key(|p| p.id);
    let mut budget = Budget::from_view(pf, policy);
    let mut stopped: Option<SizingBound> = None;
    let mut out = Vec::with_capacity(order.len());
    for (i, plan) in order.into_iter().enumerate() {
        let l = liq.iter().find(|l| l.symbol == plan.symbol);
        let (mut d, unit, stop) = size_with(plan, pf, l, policy, &budget);
        d.rank = i as u32 + 1;
        d.as_of = as_of;
        if stopped.is_none() {
            stopped = match stop {
                Stop::None => None,
                Stop::OpenRisk => Some(SizingBound::Risk),
                Stop::Slots => Some(SizingBound::Slots),
            };
        }
        if let Some(bound) = stopped {
            d.qty = 0;
            d.notional = Money::ZERO;
            d.risk = Money::ZERO;
            d.binding = bound;
        } else if d.qty > 0 {
            budget.consume(plan, unit, &d);
        }
        out.push(d);
    }
    out
}
