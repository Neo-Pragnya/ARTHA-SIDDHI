//! Sizing (docs/09 §4.1): each bound binds in a constructed case, zero cases, monotonicity.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::many_single_char_names
)]

mod common;

use artha_core::prelude::*;
use artha_core::samples;
use artha_portfolio::{Liquidity, growth_fraction, size_plan, unit_cost};
use common::{buckets, liq, plan, policy, view};
use proptest::prelude::*;

/// Base case: E = 20, r = 0.5, cost 0.02 (loss 0.52), target 21.5, p_lo 0.6, equity 100k.
/// Bounds: risk 961, cash 4975, position cap 500, liquidity 5000, bucket (25/110 × 100k)/20.1 = 1130.
fn base() -> (TradePlan, Liquidity, Policy) {
    (plan(1, 1, 20.0, 0.5, 21.5, 0.6), liq(1), policy())
}

#[test]
fn base_case_bounds_are_exact() {
    let (p, l, pol) = base();
    let b = buckets(100_000.0);
    let d = size_plan(&p, &view(100_000.0, 100_000.0, &b), &l, &pol);
    assert_eq!(
        (
            d.qty_by_risk,
            d.qty_by_cash,
            d.qty_by_position_cap,
            d.qty_by_liquidity,
            d.qty_by_bucket
        ),
        (961, 4975, 500, 5000, 1130)
    );
    assert_eq!((d.qty, d.binding), (500, SizingBound::PositionCap));
    assert_eq!(d.notional, Money::from_dollars(10_000.0));
    assert_eq!(d.risk, Money::from_dollars(260.0));
    assert_eq!(d.kelly_scale, 1.0);
    assert_eq!(
        (d.rank, d.plan, d.utility),
        (1, PlanId(1), p.outcome.exp_r_net_lo)
    );
}

#[test]
fn risk_binds() {
    let (p, l, mut pol) = base();
    pol.max_position_frac = 1.0;
    let b = buckets(100_000.0);
    let d = size_plan(&p, &view(100_000.0, 100_000.0, &b), &l, &pol);
    assert_eq!((d.qty, d.binding), (961, SizingBound::Risk));
}

#[test]
fn kelly_binds_when_the_kelly_term_sets_the_fraction() {
    let (p, l, mut pol) = base();
    pol.max_position_frac = 1.0;
    pol.kelly_fraction = 0.01; // 0.01 × f* ≈ 0.0046 < 0.005
    let b = buckets(100_000.0);
    let d = size_plan(&p, &view(100_000.0, 100_000.0, &b), &l, &pol);
    // Net R: target 3 − 0.04, stop −1 − 0.04; f* = E[R]/E[R²].
    let (a, b) = (2.96_f64, -1.04_f64);
    let f_star = (0.6 * a + 0.4 * b) / (0.6 * a * a + 0.4 * b * b);
    assert!((growth_fraction(&p.outcome) - f_star).abs() < 1e-12);
    let expect = ((0.01 * f_star * 100_000.0 * 1e6).floor() as i64) / 520_000;
    assert_eq!((d.qty, d.binding), (expect, SizingBound::Kelly));
    assert!((d.kelly_scale - 0.01 * f_star / 0.005).abs() < 1e-12);
}

#[test]
fn cash_binds() {
    let (p, l, pol) = base();
    let b = buckets(100_000.0);
    let mut v = view(100_000.0, 100_000.0, &b);
    v.cash.reserved = Money::from_dollars(95_000.0);
    let d = size_plan(&p, &v, &l, &pol);
    assert_eq!((d.qty, d.binding), (248, SizingBound::Cash), "5000 / 20.10");
}

#[test]
fn liquidity_binds() {
    let (p, mut l, pol) = base();
    l.adv20 = 40_000.0;
    let b = buckets(100_000.0);
    let d = size_plan(&p, &view(100_000.0, 100_000.0, &b), &l, &pol);
    assert_eq!((d.qty, d.binding), (200, SizingBound::Liquidity));
    l.adv20 = 1e9;
    l.avg_minute_volume = 150.0; // 0.1 × 150 × 10
    let d = size_plan(&p, &view(100_000.0, 100_000.0, &b), &l, &pol);
    assert_eq!((d.qty, d.binding), (150, SizingBound::Liquidity));
}

#[test]
fn bucket_binds() {
    let (p, l, pol) = base();
    let mut b = buckets(100_000.0);
    let open = b.iter_mut().find(|s| s.id == BucketId::Open).unwrap();
    open.used = open.envelope - Money::from_dollars(2_010.0);
    let d = size_plan(&p, &view(100_000.0, 100_000.0, &b), &l, &pol);
    assert_eq!((d.qty, d.binding), (100, SizingBound::Bucket));
}

#[test]
fn ties_go_to_the_earlier_bound() {
    let (p, mut l, mut pol) = base();
    pol.max_position_frac = 1.0;
    pol.max_adv_frac = 0.5;
    l.adv20 = 1_922.0; // liquidity 961 = risk 961
    let b = buckets(100_000.0);
    let d = size_plan(&p, &view(100_000.0, 100_000.0, &b), &l, &pol);
    assert_eq!(
        (d.qty, d.qty_by_liquidity, d.binding),
        (961, 961, SizingBound::Risk)
    );
}

#[test]
fn zero_stop_distance_negative_edge_and_small_notional_give_zero() {
    let (_, l, pol) = base();
    let b = buckets(100_000.0);
    let v = view(100_000.0, 100_000.0, &b);
    let mut p = plan(1, 1, 20.0, 0.0, 21.5, 0.6);
    p.est_cost_per_share = 0.0;
    let d = size_plan(&p, &v, &l, &pol);
    assert_eq!((d.qty, d.binding), (0, SizingBound::Zero), "zero loss per share");
    let p = plan(1, 1, 20.0, 0.5, 20.1, 0.3); // f* < 0
    let d = size_plan(&p, &v, &l, &pol);
    assert_eq!(
        (d.qty, d.binding, d.kelly_scale),
        (0, SizingBound::Kelly, 0.0),
        "negative edge: Kelly is the bound that reached zero"
    );
    let p = plan(1, 1, 20.0, 0.5, 19.0, 0.9); // target below entry
    assert_eq!(size_plan(&p, &v, &l, &pol).qty, 0);
    let mut small = l;
    small.adv20 = 4_000.0; // 20 shares × $20 = $400 < $500
    let p = plan(1, 1, 20.0, 0.5, 21.5, 0.6);
    let d = size_plan(&p, &v, &small, &pol);
    assert_eq!(
        (d.qty, d.qty_by_liquidity, d.binding),
        (0, 20, SizingBound::MinNotional)
    );
}

#[test]
fn a_zero_bound_is_named() {
    let (p, l, pol) = base();
    let b = buckets(100_000.0);
    let mut v = view(100_000.0, 100_000.0, &b);
    v.cash.reserved = Money::from_dollars(100_000.0);
    let d = size_plan(&p, &v, &l, &pol);
    assert_eq!((d.qty, d.binding), (0, SizingBound::Cash));
    let mut b = buckets(100_000.0);
    let open = b.iter_mut().find(|s| s.id == BucketId::Open).unwrap();
    open.used = open.envelope;
    let d = size_plan(&p, &view(100_000.0, 100_000.0, &b), &l, &pol);
    assert_eq!((d.qty, d.binding), (0, SizingBound::Bucket));
    let mut dry = l;
    dry.adv20 = 0.0;
    let d = size_plan(&p, &view(100_000.0, 100_000.0, &buckets(100_000.0)), &dry, &pol);
    assert_eq!((d.qty, d.binding), (0, SizingBound::Liquidity));
}

#[test]
fn fixed_fraction_sizing_ignores_the_edge() {
    let (_, l, mut pol) = base();
    pol.max_position_frac = 1.0;
    pol.kelly_enabled = false;
    pol.risk_per_trade = 0.0025;
    let b = buckets(100_000.0);
    let v = view(100_000.0, 100_000.0, &b);
    let p = plan(1, 1, 20.0, 0.5, 20.1, 0.3); // f* < 0
    let d = size_plan(&p, &v, &l, &pol);
    // 0.0025 × 100 000 / 0.52 = 480.7
    assert_eq!((d.qty, d.binding, d.kelly_scale), (480, SizingBound::Risk, 1.0));
}

/// A three-outcome estimate: target `a`, stop `b`, timeouts at `t` with probability `q`, target probability `p`.
fn three(p: f64, q: f64, a: f64, b: f64, t: f64) -> OutcomeEstimate {
    let mut o = samples::outcome();
    let s = (1.0 - p - q).max(0.0);
    o.exp_r_net_lo = p * a + s * b + q * t;
    o.r2_net_lo = p * a * a + s * b * b + q * t * t;
    o
}

proptest! {
    #[test]
    fn growth_fraction_is_positive_exactly_with_a_positive_edge(
        p in 0.0..1.0f64, q in 0.0..1.0f64, a in 0.1..5.0f64, b in -1.5..-0.9f64, t in -0.9..0.1f64,
    ) {
        let q = q * (1.0 - p);
        let o = three(p, q, a, b, t);
        prop_assert_eq!(growth_fraction(&o) > 0.0, o.exp_r_net_lo > 0.0);
    }

    #[test]
    fn growth_fraction_is_non_decreasing_in_p_lo_for_two_outcomes(
        p in 0.0..0.99f64, dp in 0.0..0.5f64, a in 0.1..5.0f64, b in -1.5..-0.9f64,
    ) {
        let p2 = (p + dp).min(1.0);
        prop_assert!(growth_fraction(&three(p2, 0.0, a, b, 0.0)) >= growth_fraction(&three(p, 0.0, a, b, 0.0)) - 1e-12);
    }

    #[test]
    fn growth_fraction_is_non_decreasing_in_p_lo_with_timeouts(
        p in 0.0..0.9f64, dp in 0.0..0.3f64, q in 0.0..0.6f64, a in 1.2..4.0f64, b in -1.2..-0.95f64,
        u in 0.0..1.0f64,
    ) {
        // Mass `dp` moves from the stop to the target, timeouts fixed. Exact when
        // p_timeout·E[(a − R)(R − b)] ≤ a·|b| (docs/09 §4.1); the domain here keeps to it.
        let q = q.min(1.0 - p - dp).max(0.0);
        let t = b + u * (a - b);
        prop_assume!(q * (a - t) * (t - b) <= a * (-b));
        let lo = growth_fraction(&three(p, q, a, b, t));
        let hi = growth_fraction(&three(p + dp, q, a, b, t));
        prop_assert!(hi >= lo - 1e-12, "{lo} -> {hi}");
    }
}

#[test]
fn market_entry_uses_the_ask_and_needs_one() {
    let (mut p, mut l, mut pol) = base();
    pol.max_position_frac = 1.0;
    p.entry = EntrySpec::Market;
    l.ask = Some(20.0);
    let b = buckets(100_000.0);
    let v = view(100_000.0, 100_000.0, &b);
    assert_eq!(size_plan(&p, &v, &l, &pol).qty, 961);
    assert_eq!(unit_cost(&p.entry, l.ask, &pol), Some(20_100_000));
    l.ask = None;
    assert_eq!(size_plan(&p, &v, &l, &pol).binding, SizingBound::Zero);
}

#[test]
fn full_position_slots_give_slots() {
    let (p, l, mut pol) = base();
    pol.max_open_positions = 0;
    let b = buckets(100_000.0);
    let d = size_plan(&p, &view(100_000.0, 100_000.0, &b), &l, &pol);
    assert_eq!((d.qty, d.binding), (0, SizingBound::Slots));
}

/// Inputs varied by the monotonicity property.
#[derive(Debug, Clone, Copy)]
struct In {
    cash: f64,
    equity: f64,
    adv: f64,
    amv: f64,
    room: f64,
    p_lo: f64,
    r: f64,
}

fn size(i: In) -> i64 {
    let (_, mut l, mut pol) = base();
    pol.max_open_risk = 1.0;
    l.adv20 = i.adv;
    l.avg_minute_volume = i.amv;
    let mut b = buckets(i.equity);
    let open = b.iter_mut().find(|s| s.id == BucketId::Open).unwrap();
    open.envelope = Money::from_dollars(i.room);
    let mut v = view(i.cash, i.equity, &b);
    v.cash.settled = Money::from_dollars(i.cash);
    let p = plan(1, 1, 20.0, i.r, 22.0, i.p_lo);
    size_plan(&p, &v, &l, &pol).qty
}

fn inputs() -> impl Strategy<Value = In> {
    (
        (
            1_000.0..200_000.0f64,
            10_000.0..500_000.0f64,
            0.0..2e6f64,
            0.0..20_000.0f64,
        ),
        (0.0..60_000.0f64, 0.05..0.95f64, 0.05..1.5f64),
    )
        .prop_map(|((cash, equity, adv, amv), (room, p_lo, r))| In {
            cash,
            equity,
            adv,
            amv,
            room,
            p_lo,
            r,
        })
}

proptest! {
    #[test]
    fn quantity_is_monotone_in_each_input(i in inputs(), k in 1.0..3.0f64) {
        let q = size(i);
        prop_assert!(size(In { cash: i.cash * k, ..i }) >= q, "cash");
        prop_assert!(size(In { equity: i.equity * k, ..i }) >= q, "equity");
        prop_assert!(size(In { adv: i.adv * k, ..i }) >= q, "adv");
        prop_assert!(size(In { amv: i.amv * k, ..i }) >= q, "minute volume");
        prop_assert!(size(In { room: i.room * k, ..i }) >= q, "bucket room");
        prop_assert!(size(In { p_lo: (i.p_lo * k).min(0.99), ..i }) >= q, "probability");
        prop_assert!(size(In { r: i.r * k, ..i }) <= q, "stop distance");
    }
}
