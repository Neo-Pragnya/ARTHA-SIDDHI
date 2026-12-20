//! The gate: every check of docs/09 §5, run every time, in `RiskCode` order.

use crate::input::{ExitOrder, GateInput, GateSubject, MarketView};
use crate::state::GateState;
use artha_core::calendar::et_instant;
use artha_core::config::Policy;
use artha_core::config::policy::{BucketWindow, EARLY_CLOSE_CUT_MIN};
use artha_core::ids::SymbolId;
use artha_core::money::{MICROS_PER_DOLLAR, Money, round_to_tick_micros, tick_micros};
use artha_core::order::{OrderKind, OrderSide};
use artha_core::plan::{EntrySpec, Side};
use artha_core::risk::{RiskCheck, RiskCode, RiskDecision, SizingBound};
use artha_core::run::Environment;
use artha_core::time::{BucketId, MINUTE_MS, Session, Ts};
use artha_portfolio::PortfolioView;

/// Value recorded for a missing age or spread (finite, so it serialises).
pub const MISSING: f64 = f64::MAX;

/// An entry (plan or manual order) reduced to what the checks read.
#[derive(Debug, Clone, Copy)]
struct Entry {
    symbol: SymbolId,
    side: Side,
    qty: i64,
    /// Reference price `E`, dollars.
    e: Option<f64>,
    /// Per-share cash need, micro-dollars: `max(E × (1 + buffer), reservation price) + commission`.
    unit: Option<i64>,
    stop: Option<f64>,
    bucket: Option<BucketId>,
    /// Planned loss per share for open risk, dollars.
    loss: f64,
    /// Latest time the entry can fill.
    last_entry: Ts,
    /// The allocation's binding bound (plans only), reported on `ZeroQuantity`.
    binding: Option<SizingBound>,
}

fn px_micros(px: f64) -> Option<i64> {
    (px.is_finite() && px > 0.0)
        .then(|| round_to_tick_micros(px))
        .flatten()
        .filter(|m| *m > 0)
}

/// `px × (1 + buffer)`, the buffer part rounded up, micro-dollars.
fn buffered(px: i64, buffer: f64) -> i64 {
    if !(buffer.is_finite() && buffer > 0.0) {
        return px;
    }
    px.saturating_add((px as f64 * buffer - 1e-3).ceil().max(0.0) as i64)
}

/// Dollars per share rounded up to micro-dollars (0 when not positive).
fn ceil_micros(x: f64) -> i64 {
    if !(x.is_finite() && x > 0.0) {
        return 0;
    }
    (x * MICROS_PER_DOLLAR as f64 - 1e-3).ceil().max(1.0) as i64
}

fn times(qty: i64, per_share: i64) -> Money {
    let n = i128::from(qty.max(0)) * i128::from(per_share);
    Money::from_micros(n.min(i128::from(i64::MAX)) as i64)
}

impl Entry {
    fn new(input: &GateInput<'_>, mkt: &MarketView<'_>, policy: &Policy) -> Option<Self> {
        let ask = mkt.quote.map(|q| q.ask);
        let b = policy.market_buffer;
        let binding = match input.subject {
            GateSubject::Plan { alloc, .. } => Some(alloc.binding),
            _ => None,
        };
        let (symbol, side, qty, kind, stop, bucket, last_entry, planned) = match input.subject {
            GateSubject::Plan { plan, alloc } => {
                let kind = match plan.entry {
                    EntrySpec::Market => OrderKind::Market,
                    EntrySpec::Limit { px } => OrderKind::Limit { px },
                    EntrySpec::StopLimit { trigger, limit } => OrderKind::StopLimit { stop: trigger, limit },
                };
                let loss = plan.r_per_share + plan.est_cost_per_share;
                (
                    plan.symbol,
                    plan.side,
                    alloc.qty,
                    kind,
                    Some(plan.stop_px),
                    Some(plan.bucket),
                    plan.expiry,
                    Some(loss),
                )
            }
            GateSubject::Manual(m) => {
                let side = if m.side == OrderSide::Buy {
                    Side::Long
                } else {
                    Side::Short
                };
                (
                    m.symbol,
                    side,
                    m.qty,
                    m.kind,
                    m.stop_px,
                    m.bucket.or(mkt.bucket),
                    mkt.now,
                    None,
                )
            }
            GateSubject::Exit(_) => return None,
        };
        let (e, reserve) = match kind {
            OrderKind::Market => (ask, ask.and_then(px_micros).map(|a| buffered(a, b))),
            OrderKind::Limit { px } => (Some(px), px_micros(px)),
            OrderKind::StopLimit { stop, limit } => (Some(stop), px_micros(limit)),
            OrderKind::Stop { px } => (Some(px), px_micros(px).map(|p| buffered(p, b))),
        };
        let e = e.filter(|p| p.is_finite() && *p > 0.0);
        let unit = match (e.and_then(px_micros), reserve) {
            (Some(em), Some(r)) => {
                Some(buffered(em, b).max(r) + ceil_micros(policy.exec.commission_per_share))
            }
            _ => None,
        };
        let loss = planned.unwrap_or(match (e, stop) {
            (Some(e), Some(s)) if s < e => e - s,
            (Some(e), _) => e,
            _ => 0.0,
        });
        Some(Self {
            symbol,
            side,
            qty,
            e,
            unit,
            stop,
            bucket,
            loss,
            last_entry,
            binding,
        })
    }
}

/// Ordered list of check results.
#[derive(Default)]
struct Checks(Vec<RiskCheck>);

impl Checks {
    fn add(&mut self, code: RiskCode, passed: bool, value: f64, limit: f64) {
        self.0.push(RiskCheck {
            code,
            passed,
            value,
            limit,
            binding: None,
        });
    }

    /// A yes/no check: value 1 when the failing condition is present, limit 0.
    fn flag(&mut self, code: RiskCode, failing: bool) {
        self.add(code, !failing, if failing { 1.0 } else { 0.0 }, 0.0);
    }
}

/// Evaluates an order against the policy (docs/09 §5). Every applicable check runs (no short
/// circuit) and records its value and limit; `approved` only when all pass. On approval the key is
/// marked seen and one order is recorded in the rate window. Each call takes a new decision id.
///
/// Plans and manual entries run all 27 checks; exits run `EnvironmentRefused`, `Halted` (passes
/// while halted — the broker queues the exit — with value 1), `SideNotAllowed` (here: the order
/// must reduce the position, `0 < qty ≤ held`, value = position after) and `DuplicateIntent`.
pub fn evaluate(
    input: &GateInput<'_>,
    pf: &PortfolioView<'_>,
    mkt: &MarketView<'_>,
    policy: &Policy,
    state: &mut GateState,
) -> RiskDecision {
    let checks = match (input.subject, Entry::new(input, mkt, policy)) {
        (GateSubject::Exit(x), _) => exit_checks(input, x, pf, mkt, state),
        (_, Some(entry)) => entry_checks(input, &entry, pf, mkt, policy, state),
        (_, None) => Checks::default(),
    };
    let approved = !checks.0.is_empty() && checks.0.iter().all(|c| c.passed);
    let id = state.next_decision_id();
    if approved {
        state.mark_seen(input.key);
        state.record_order(mkt.now);
    }
    RiskDecision {
        id,
        subject: input.risk_subject(),
        as_of: mkt.now,
        approved,
        checks: checks.0,
        policy_version: policy.version,
        client_ref: None,
    }
}

fn exit_checks(
    input: &GateInput<'_>,
    x: ExitOrder,
    pf: &PortfolioView<'_>,
    mkt: &MarketView<'_>,
    state: &GateState,
) -> Checks {
    let mut c = Checks::default();
    c.flag(RiskCode::EnvironmentRefused, input.env == Environment::Live);
    c.add(RiskCode::Halted, true, if mkt.halted { 1.0 } else { 0.0 }, 0.0);
    let held = pf.position(x.symbol).map_or(0, |p| p.qty);
    let after = if x.side == OrderSide::Sell {
        held - x.qty
    } else {
        held + x.qty
    };
    let reduces = x.side == OrderSide::Sell && x.qty > 0 && x.qty <= held;
    c.add(RiskCode::SideNotAllowed, reduces, after as f64, 0.0);
    c.flag(RiskCode::DuplicateIntent, state.seen(input.key));
    c
}

/// True when `now` is inside `w` and before its entry cut-off on the view's day.
fn before_cutoff(w: &BucketWindow, mkt: &MarketView<'_>) -> bool {
    if w.wraps() && mkt.now >= mkt.bounds.open {
        return true; // evening part of a wrapping window: its cut-off is on the next day
    }
    mkt.now < w.entry_deadline(mkt.day, &mkt.bounds)
}

/// `flat_by` on the view's day; on an early close no later than the bucket cut before the close.
fn flat_by(policy: &Policy, mkt: &MarketView<'_>) -> Ts {
    let (h, m) = policy.flat_by;
    let t = et_instant(mkt.day, u32::from(h), u32::from(m));
    if mkt.bounds.early_close {
        t.min(mkt.bounds.close.plus_ms(-EARLY_CLOSE_CUT_MIN * MINUTE_MS))
    } else {
        t
    }
}

fn entry_checks(
    input: &GateInput<'_>,
    en: &Entry,
    pf: &PortfolioView<'_>,
    mkt: &MarketView<'_>,
    policy: &Policy,
    state: &GateState,
) -> Checks {
    use RiskCode as K;
    let mut c = Checks::default();
    let now = mkt.now;
    c.flag(K::EnvironmentRefused, input.env == Environment::Live);
    c.flag(K::KillSwitch, state.kill().is_engaged());

    // Both loss checks state a loss as a positive fraction against a positive limit and pass when
    // `value ≤ limit` (docs/09 §5): the day's loss of start-of-day equity (negative on an up day) and
    // the drawdown from peak equity. The daily check also fails once the day's entries are blocked.
    let daily_loss = if pf.equity_at_open.micros() > 0 {
        (-pf.day_pnl()).dollars() / pf.equity_at_open.dollars()
    } else {
        0.0
    };
    let daily_ok = pf.equity_at_open.micros() > 0
        && -pf.day_pnl() <= pf.frac_of_open_equity(policy.max_daily_loss)
        && !state.entries_blocked(mkt.day);
    c.add(K::DailyLossLimit, daily_ok, daily_loss, policy.max_daily_loss);
    let dd_ok = pf.peak_equity - pf.equity <= pf.frac_of_peak(policy.max_drawdown);
    c.add(K::DrawdownLimit, dd_ok, pf.drawdown(), policy.max_drawdown);

    let age = |t: Option<Ts>| t.map(|t| now.ms_since(t).max(0) as f64 / 1000.0);
    let worst = match (age(mkt.quote.map(|q| q.ts)), age(mkt.features_ts)) {
        (Some(a), Some(b)) => a.max(b),
        _ => MISSING,
    };
    let max_age = f64::from(policy.max_data_age_s);
    c.add(K::StaleData, worst <= max_age, worst, max_age);
    c.flag(K::Halted, mkt.halted);
    let inside = mkt.session == Session::Regular || (mkt.session == Session::Pre && policy.allow_premarket);
    c.flag(K::OutsideSession, !inside);
    let open = en
        .bucket
        .and_then(|b| policy.bucket(b))
        .is_some_and(|w| Some(w.id) == mkt.bucket && w.enabled && w.entries && before_cutoff(w, mkt));
    c.flag(K::BucketClosed, !open);
    c.flag(K::SideNotAllowed, en.side == Side::Short && !policy.allow_short);

    let e = en.e.unwrap_or(0.0);
    c.add(
        K::PriceBelowMin,
        en.e.is_some() && e >= policy.min_price,
        e,
        policy.min_price,
    );
    let pump = mkt.pump_score.unwrap_or(0.0);
    c.add(K::PumpRisk, pump < policy.pump_block, pump, policy.pump_block);
    let restricted = mkt
        .catalysts
        .iter()
        .filter(|k| k.symbol == en.symbol && k.ts >= mkt.catalysts_since && k.ts <= now)
        .filter(|k| policy.restricted_catalysts.contains(&k.kind))
        .count();
    c.add(K::EventRestricted, restricted == 0, restricted as f64, 0.0);
    c.add(K::ZeroQuantity, en.qty > 0, en.qty as f64, 0.0);
    if en.qty <= 0
        && let Some(last) = c.0.last_mut()
    {
        last.binding = en.binding;
    }

    let (stop_ok, ticks) = match (en.e.and_then(px_micros), en.stop.and_then(px_micros)) {
        (Some(em), Some(sm)) => {
            let tick = tick_micros(e);
            let dist = em - sm;
            (
                dist > 0 && dist >= i64::from(policy.min_stop_ticks) * tick,
                dist as f64 / tick as f64,
            )
        }
        _ => (false, 0.0),
    };
    c.add(K::InvalidStop, stop_ok, ticks, f64::from(policy.min_stop_ticks));

    let need = en.unit.map(|u| times(en.qty, u));
    let available = pf.available();
    let cash_ok = need.map_or(en.qty <= 0, |n| n <= available);
    c.add(
        K::InsufficientCash,
        cash_ok,
        need.unwrap_or(Money::ZERO).dollars(),
        available.dollars(),
    );
    let bucket = en.bucket.and_then(|b| pf.bucket(b));
    let (in_bucket, envelope) =
        bucket.map_or((Money::ZERO, Money::ZERO), |s| (s.used + s.reserved, s.envelope));
    let after_bucket = in_bucket + need.unwrap_or(Money::ZERO);
    let env_ok = bucket.is_some() && (need.is_some() || en.qty <= 0) && after_bucket <= envelope;
    c.add(
        K::BucketEnvelope,
        env_ok,
        after_bucket.dollars(),
        envelope.dollars(),
    );

    let notional = if en.qty > 0 {
        Money::notional(e, en.qty)
    } else {
        Money::ZERO
    };
    let cap = pf.frac_of_open_equity(policy.max_position_frac);
    c.add(K::PositionCap, notional <= cap, notional.dollars(), cap.dollars());
    let sym = pf.symbol_exposure(en.symbol) + notional;
    let sym_cap = pf.frac_of_equity(policy.max_symbol_frac);
    c.add(
        K::SymbolConcentration,
        sym <= sym_cap,
        sym.dollars(),
        sym_cap.dollars(),
    );
    let sector_cap = pf.frac_of_equity(policy.max_sector_frac);
    let sector_of = |s: SymbolId| mkt.universe.get(s).map(|i| i.sector);
    match sector_of(en.symbol) {
        Some(sector) => {
            let x = pf.exposure_where(|s| sector_of(s) == Some(sector)) + notional;
            c.add(K::SectorCap, x <= sector_cap, x.dollars(), sector_cap.dollars());
        }
        None => c.add(K::SectorCap, false, notional.dollars(), 0.0),
    }
    let gross = pf.gross_committed() + notional;
    let gross_cap = pf.frac_of_equity(policy.max_gross_frac);
    c.add(
        K::GrossExposure,
        gross <= gross_cap,
        gross.dollars(),
        gross_cap.dollars(),
    );
    let slots = pf.open_slots() + u32::from(!pf.occupies(en.symbol));
    c.add(
        K::MaxOpenPositions,
        slots <= policy.max_open_positions,
        f64::from(slots),
        f64::from(policy.max_open_positions),
    );
    let risk = pf.committed_risk() + times(en.qty, ceil_micros(en.loss));
    let risk_cap = pf.frac_of_equity(policy.max_open_risk);
    c.add(K::OpenRisk, risk <= risk_cap, risk.dollars(), risk_cap.dollars());
    let liq_cap = (policy.max_adv_frac * mkt.adv20).floor();
    let liq_cap = if liq_cap.is_finite() {
        liq_cap.max(0.0)
    } else {
        0.0
    };
    c.add(K::LiquidityCap, en.qty as f64 <= liq_cap, en.qty as f64, liq_cap);
    let spread = mkt.quote.and_then(|q| q.spread_bps());
    c.add(
        K::SpreadWide,
        spread.is_some_and(|s| s <= policy.max_spread_bps),
        spread.unwrap_or(MISSING),
        policy.max_spread_bps,
    );
    let n = state.orders_in_window(now);
    c.add(
        K::OrderRate,
        n < policy.max_orders_per_min,
        f64::from(n),
        f64::from(policy.max_orders_per_min),
    );
    c.flag(K::DuplicateIntent, state.seen(input.key));
    let flat = flat_by(policy, mkt);
    let past = en.last_entry.ms_since(flat) as f64 / MINUTE_MS as f64;
    c.add(
        K::OvernightNotAllowed,
        policy.allow_overnight || en.last_entry < flat,
        past,
        0.0,
    );
    c
}
