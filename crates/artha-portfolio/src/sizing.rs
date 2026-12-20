//! Sizing of one plan: fractional-Kelly risk and five whole-share bounds (docs/09 §4.1).

use crate::arith::{buffered, ceil_micros, frac_floor, px_micros, shares, times};
use crate::view::PortfolioView;
use artha_core::config::Policy;
use artha_core::ids::SymbolId;
use artha_core::inference::OutcomeEstimate;
use artha_core::money::Money;
use artha_core::order::OrderKind;
use artha_core::plan::{EntrySpec, TradePlan};
use artha_core::risk::{AllocationDecision, SizingBound};
use artha_core::time::BucketId;
use std::collections::BTreeSet;

/// Liquidity and quote inputs of one symbol for sizing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Liquidity {
    /// Symbol.
    pub symbol: SymbolId,
    /// 20-session average daily volume, shares.
    pub adv20: f64,
    /// Average volume per regular-session minute today, shares.
    pub avg_minute_volume: f64,
    /// Latest ask, dollars (the reference price of a market entry).
    pub ask: Option<f64>,
}

/// Entry reference price `E`, dollars: the limit, the trigger of a stop-limit, or the ask for a market entry.
pub fn entry_px(entry: &EntrySpec, ask: Option<f64>) -> Option<f64> {
    match *entry {
        EntrySpec::Market => ask,
        EntrySpec::Limit { px } => Some(px),
        EntrySpec::StopLimit { trigger, .. } => Some(trigger),
    }
    .filter(|p| p.is_finite() && *p > 0.0)
}

/// Per-share reservation price in micro-dollars: the limit, or `ask × (1 + market_buffer)` for market.
fn reserve_px_micros(kind: &OrderKind, ask: Option<f64>, buffer: f64) -> Option<i64> {
    match *kind {
        OrderKind::Market => ask.and_then(px_micros).map(|a| buffered(a, buffer)),
        OrderKind::Limit { px } => px_micros(px),
        OrderKind::StopLimit { limit, .. } => px_micros(limit),
        OrderKind::Stop { px } => px_micros(px).map(|p| buffered(p, buffer)),
    }
}

/// The order kind a plan's entry becomes.
pub fn entry_kind(entry: &EntrySpec) -> OrderKind {
    match *entry {
        EntrySpec::Market => OrderKind::Market,
        EntrySpec::Limit { px } => OrderKind::Limit { px },
        EntrySpec::StopLimit { trigger, limit } => OrderKind::StopLimit { stop: trigger, limit },
    }
}

/// Reservation of a buy order: `qty × reserve_px + estimated fees` (docs/09 §2), micro-dollars.
/// `None` when the price is missing or not positive, or `qty ≤ 0`.
pub fn reservation_amount(kind: &OrderKind, qty: i64, ask: Option<f64>, policy: &Policy) -> Option<Money> {
    if qty <= 0 {
        return None;
    }
    let px = reserve_px_micros(kind, ask, policy.market_buffer)?;
    let fee = ceil_micros(policy.exec.commission_per_share).unwrap_or(0);
    Some(times(qty, px.saturating_add(fee)))
}

/// Cash consumed per share by sizing and the allocator, micro-dollars: the larger of
/// `E × (1 + market_buffer)` and the reservation price, plus the commission per share (rounded up).
/// Never smaller than the per-share reservation, so a sized quantity always fits its reservation.
pub fn unit_cost(entry: &EntrySpec, ask: Option<f64>, policy: &Policy) -> Option<i64> {
    let e = px_micros(entry_px(entry, ask)?)?;
    let reserve = reserve_px_micros(&entry_kind(entry), ask, policy.market_buffer)?;
    let fee = ceil_micros(policy.exec.commission_per_share).unwrap_or(0);
    Some(buffered(e, policy.market_buffer).max(reserve).saturating_add(fee))
}

/// What is left to spend while sizing: taken from a view, consumed by the allocator as it funds plans.
#[derive(Debug, Clone)]
pub(crate) struct Budget {
    /// Cash still available, micro-dollars.
    pub(crate) available: Money,
    /// Room left in each bucket's envelope.
    pub(crate) bucket_room: Vec<(BucketId, Money)>,
    /// Open risk still allowed.
    pub(crate) risk_room: Money,
    /// Symbols holding a position slot.
    pub(crate) symbols: BTreeSet<SymbolId>,
    /// `max_open_positions`.
    pub(crate) max_slots: usize,
}

impl Budget {
    /// The budget of the portfolio as it is.
    pub(crate) fn from_view(pf: &PortfolioView<'_>, policy: &Policy) -> Self {
        let bucket_room = pf
            .buckets
            .iter()
            .map(|b| {
                let room = b.envelope - b.used - b.reserved;
                (b.id, if room.is_negative() { Money::ZERO } else { room })
            })
            .collect();
        let risk_room = pf.frac_of_equity(policy.max_open_risk) - pf.committed_risk();
        let symbols = pf
            .positions
            .iter()
            .map(|p| p.symbol)
            .chain(pf.working.iter().map(|w| w.symbol))
            .collect();
        Self {
            available: pf.available(),
            bucket_room,
            risk_room: if risk_room.is_negative() {
                Money::ZERO
            } else {
                risk_room
            },
            symbols,
            max_slots: policy.max_open_positions as usize,
        }
    }

    /// Room left in bucket `id` (zero if unknown).
    pub(crate) fn room(&self, id: BucketId) -> Money {
        self.bucket_room
            .iter()
            .find(|(b, _)| *b == id)
            .map_or(Money::ZERO, |(_, m)| *m)
    }

    /// True when funding `symbol` would need a slot and none is left.
    pub(crate) fn slots_full_for(&self, symbol: SymbolId) -> bool {
        !self.symbols.contains(&symbol) && self.symbols.len() >= self.max_slots
    }

    /// Consumes what a funded decision commits.
    pub(crate) fn consume(&mut self, plan: &TradePlan, unit: i64, d: &AllocationDecision) {
        let spent = times(d.qty, unit);
        self.available -= spent;
        if let Some((_, room)) = self.bucket_room.iter_mut().find(|(b, _)| *b == plan.bucket) {
            *room -= spent;
        }
        self.risk_room -= d.risk;
        self.symbols.insert(plan.symbol);
    }
}

/// Why a sizing came out as it did, beyond the decision itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    /// Not stopped.
    None,
    /// The open-risk budget is exhausted.
    OpenRisk,
    /// `max_open_positions` is reached.
    Slots,
}

/// A decision with every quantity zero and binding `Zero`.
fn zero(plan: &TradePlan, pf: &PortfolioView<'_>) -> AllocationDecision {
    AllocationDecision {
        plan: plan.id,
        as_of: pf.as_of,
        rank: 0,
        utility: plan.outcome.exp_r_net_lo,
        qty: 0,
        notional: Money::ZERO,
        risk: Money::ZERO,
        binding: SizingBound::Zero,
        qty_by_risk: 0,
        qty_by_cash: 0,
        qty_by_position_cap: 0,
        qty_by_liquidity: 0,
        qty_by_bucket: 0,
        kelly_scale: 0.0,
    }
}

/// Growth-optimal fraction of equity at risk to second order, `f* = exp_r_net_lo / r2_net_lo` (docs/09 §4.1;
/// Kelly 1956, Thorp 2006): maximising `E[ln(1 + f·R)]` gives `f* ≈ μ/E[R²]` for small `f`. Uses the same
/// conservative distribution of net R as the edge rule. Zero when either moment is not finite or `r2_net_lo ≤ 0`;
/// positive exactly when `exp_r_net_lo > 0` (for a consistent estimate `r2_net_lo ≥ exp_r_net_lo² > 0`).
pub fn growth_fraction(outcome: &OutcomeEstimate) -> f64 {
    let (mu, r2) = (outcome.exp_r_net_lo, outcome.r2_net_lo);
    if !(mu.is_finite() && r2.is_finite() && r2 > 0.0) {
        return 0.0;
    }
    mu / r2
}

/// How the risk fraction came out.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fraction {
    /// `f* ≤ 0` with Kelly sizing on: nothing is funded (binding `Kelly`).
    NoEdge,
    /// `f` of equity at risk; `true` when the Kelly term set it (below `risk_per_trade`).
    At(f64, bool),
}

/// Risk fraction of equity `f = min(risk_per_trade, kelly_fraction × f*)`, or `risk_per_trade` when
/// `kelly_enabled` is false (fixed-fraction sizing).
fn risk_fraction(plan: &TradePlan, policy: &Policy) -> Fraction {
    let fixed = if policy.risk_per_trade.is_finite() {
        policy.risk_per_trade.max(0.0)
    } else {
        0.0
    };
    if !policy.kelly_enabled {
        return Fraction::At(fixed, false);
    }
    let f_star = growth_fraction(&plan.outcome);
    let kelly = policy.kelly_fraction * f_star;
    if !(f_star > 0.0 && kelly.is_finite() && kelly > 0.0) {
        return Fraction::NoEdge;
    }
    if kelly < fixed {
        Fraction::At(kelly, true)
    } else {
        Fraction::At(fixed, false)
    }
}

/// Sizes `plan` against `budget` (docs/09 §4.1). Returns the decision (rank 0), the per-share
/// cash cost used, and whether a portfolio-wide budget stopped it.
pub(crate) fn size_with(
    plan: &TradePlan,
    pf: &PortfolioView<'_>,
    liq: Option<&Liquidity>,
    policy: &Policy,
    budget: &Budget,
) -> (AllocationDecision, i64, Stop) {
    let ask = liq.and_then(|l| l.ask);
    let loss = plan.r_per_share + plan.est_cost_per_share;
    let (Some(e), Some(unit), Some(loss_micros)) = (
        entry_px(&plan.entry, ask),
        unit_cost(&plan.entry, ask, policy),
        ceil_micros(loss),
    ) else {
        return (zero(plan, pf), 0, Stop::None);
    };
    let Some(e_micros) = px_micros(e) else {
        return (zero(plan, pf), 0, Stop::None);
    };
    let fraction = risk_fraction(plan, policy);
    let (f, by_kelly) = match fraction {
        Fraction::NoEdge => (0.0, false),
        Fraction::At(f, k) => (f, k),
    };
    let kelly_scale = if policy.risk_per_trade > 0.0 {
        f / policy.risk_per_trade
    } else {
        0.0
    };

    let by_trade_risk = shares(frac_floor(pf.equity_at_open, f), loss_micros);
    let by_open_risk = shares(budget.risk_room, loss_micros);
    let qty_by_risk = by_trade_risk.min(by_open_risk);
    let qty_by_cash = shares(budget.available, unit);
    let qty_by_position_cap = shares(pf.frac_of_open_equity(policy.max_position_frac), e_micros);
    let qty_by_liquidity = liq.map_or(0, |l| liquidity_bound(l, policy));
    let qty_by_bucket = shares(budget.room(plan.bucket), unit);

    let bounds = [
        (SizingBound::Risk, qty_by_risk),
        (SizingBound::Cash, qty_by_cash),
        (SizingBound::PositionCap, qty_by_position_cap),
        (SizingBound::Liquidity, qty_by_liquidity),
        (SizingBound::Bucket, qty_by_bucket),
    ];
    // Ties go to the earlier bound: `min_by_key` keeps the first minimum. When the minimum is zero this
    // names the first bound that reached zero, in the order Risk, Cash, PositionCap, Liquidity, Bucket.
    let (mut binding, mut qty) = bounds
        .into_iter()
        .min_by_key(|&(_, q)| q)
        .unwrap_or((SizingBound::Zero, 0));
    qty = qty.max(0);
    if binding == SizingBound::Risk && by_kelly && by_trade_risk <= by_open_risk {
        binding = SizingBound::Kelly;
    }
    let mut stop = Stop::None;
    if fraction == Fraction::NoEdge {
        // `f* ≤ 0`: Kelly is the bound that reached zero, whatever the others allow.
        qty = 0;
        binding = SizingBound::Kelly;
    } else if qty == 0 {
        if binding == SizingBound::Risk && by_open_risk < by_trade_risk {
            stop = Stop::OpenRisk;
        }
    } else if budget.slots_full_for(plan.symbol) {
        qty = 0;
        binding = SizingBound::Slots;
        stop = Stop::Slots;
    } else if Money::notional(e, qty) < Money::from_dollars(policy.min_notional) {
        qty = 0;
        binding = SizingBound::MinNotional;
    }
    let d = AllocationDecision {
        plan: plan.id,
        as_of: pf.as_of,
        rank: 0,
        utility: plan.outcome.exp_r_net_lo,
        qty,
        notional: Money::notional(e, qty),
        risk: times(qty, loss_micros),
        binding,
        qty_by_risk,
        qty_by_cash,
        qty_by_position_cap,
        qty_by_liquidity,
        qty_by_bucket,
        kelly_scale,
    };
    (d, unit, stop)
}

/// `floor(min(max_adv_frac × adv20, max_participation × avg_minute_volume × fill_minutes))` shares.
pub fn liquidity_bound(l: &Liquidity, policy: &Policy) -> i64 {
    let by_adv = policy.max_adv_frac * l.adv20;
    let by_flow = policy.max_participation * l.avg_minute_volume * f64::from(policy.fill_minutes);
    let x = by_adv.min(by_flow).floor();
    if x.is_finite() && x > 0.0 {
        x.min(i64::MAX as f64) as i64
    } else {
        0
    }
}

/// Sizes one plan against the portfolio as it is (docs/09 §4.1); `rank` is 1.
///
/// `qty = max(0, min(bounds))`, zero below `min_notional`, when `max_open_positions` is reached, or
/// when the plan has no positive loss per share, no positive growth fraction `f*` (with Kelly sizing on)
/// or no reference price. With `qty = 0`, `binding` names the bound that reached zero: `Kelly` (`f* ≤ 0`),
/// then the first zero of Risk, Cash, PositionCap, Liquidity, Bucket, then `Slots`, then `MinNotional`;
/// `Zero` only when nothing can be sized (`loss ≤ 0` or no reference price).
pub fn size_plan(
    plan: &TradePlan,
    pf: &PortfolioView<'_>,
    liq: &Liquidity,
    policy: &Policy,
) -> AllocationDecision {
    let budget = Budget::from_view(pf, policy);
    let liq = (liq.symbol == plan.symbol).then_some(liq);
    let (mut d, _, _) = size_with(plan, pf, liq, policy, &budget);
    d.rank = 1;
    d
}
