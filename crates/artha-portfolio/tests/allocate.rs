//! Allocator (docs/09 §4.2): utility order, aggregate budgets, input-order independence, stops.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::many_single_char_names
)]

mod common;

use artha_core::prelude::*;
use artha_core::samples;
use artha_portfolio::{Liquidity, allocate, unit_cost};
use common::{buckets, liq, plan, policy, view};
use proptest::prelude::*;

fn with_utility(mut p: TradePlan, u: f64) -> TradePlan {
    p.outcome.exp_r_net_lo = u;
    p
}

#[test]
fn funding_follows_utility_and_consumes_cash() {
    let pol = policy();
    let b = buckets(100_000.0);
    let mut v = view(100_000.0, 100_000.0, &b);
    v.cash.reserved = Money::from_dollars(100_000.0 - 15_000.0); // room for one $10k position
    let plans = [
        with_utility(plan(1, 1, 20.0, 0.5, 21.5, 0.6), 0.10),
        with_utility(plan(2, 2, 20.0, 0.5, 21.5, 0.6), 0.30),
        with_utility(plan(3, 3, 20.0, 0.5, 21.5, 0.6), 0.20),
    ];
    let refs: Vec<&TradePlan> = plans.iter().collect();
    let liqs = [liq(1), liq(2), liq(3)];
    let d = allocate(&refs, &v, &liqs, &pol, samples::ts());
    let ids: Vec<u64> = d.iter().map(|x| x.plan.0).collect();
    assert_eq!(ids, vec![2, 3, 1]);
    assert_eq!(d.iter().map(|x| x.rank).collect::<Vec<_>>(), vec![1, 2, 3]);
    assert_eq!((d[0].qty, d[0].binding), (500, SizingBound::PositionCap));
    // 15000 − 500 × 20.10 = 4950 left → 246 shares.
    assert_eq!((d[1].qty, d[1].binding), (246, SizingBound::Cash));
    assert_eq!(
        (d[2].qty, d[2].binding),
        (0, SizingBound::Cash),
        "cash reached zero"
    );
}

#[test]
fn equal_utility_breaks_ties_by_plan_id_and_skips_non_proposed() {
    let pol = policy();
    let b = buckets(100_000.0);
    let v = view(100_000.0, 100_000.0, &b);
    let mut approved = plan(4, 4, 20.0, 0.5, 21.5, 0.6);
    approved.status = PlanStatus::Approved;
    let plans = [
        plan(9, 1, 20.0, 0.5, 21.5, 0.6),
        plan(5, 2, 20.0, 0.5, 21.5, 0.6),
        approved,
    ];
    let refs: Vec<&TradePlan> = plans.iter().collect();
    let d = allocate(&refs, &v, &[liq(1), liq(2), liq(4)], &pol, samples::ts());
    assert_eq!(d.iter().map(|x| x.plan.0).collect::<Vec<_>>(), vec![5, 9]);
}

#[test]
fn position_slots_stop_funding_with_slots() {
    let mut pol = policy();
    pol.max_open_positions = 1;
    let b = buckets(100_000.0);
    let v = view(100_000.0, 100_000.0, &b);
    let plans = [plan(1, 1, 20.0, 0.5, 21.5, 0.6), plan(2, 2, 20.0, 0.5, 21.5, 0.6)];
    let refs: Vec<&TradePlan> = plans.iter().collect();
    let d = allocate(&refs, &v, &[liq(1), liq(2)], &pol, samples::ts());
    assert_eq!((d[0].qty, d[1].qty, d[1].binding), (500, 0, SizingBound::Slots));
}

#[test]
fn open_risk_budget_scales_then_stops_with_risk() {
    let mut pol = policy();
    pol.max_position_frac = 1.0;
    pol.max_open_risk = 0.007; // $700: one full $500 risk budget, then $200
    let mut b = buckets(100_000.0);
    for s in &mut b {
        s.envelope = Money::from_dollars(100_000.0);
    }
    let v = view(100_000.0, 100_000.0, &b);
    let plans: Vec<TradePlan> = (1..=4)
        .map(|i| with_utility(plan(i, i as u32, 20.0, 0.5, 21.5, 0.6), 1.0 - i as f64 / 10.0))
        .collect();
    let refs: Vec<&TradePlan> = plans.iter().collect();
    let liqs: Vec<Liquidity> = (1..=4).map(liq).collect();
    let d = allocate(&refs, &v, &liqs, &pol, samples::ts());
    assert_eq!((d[0].qty, d[0].binding), (961, SizingBound::Risk));
    // 700 − 961 × 0.52 = 200.28 → 385 shares
    assert_eq!((d[1].qty, d[1].binding), (385, SizingBound::Risk));
    assert_eq!((d[2].qty, d[2].binding), (0, SizingBound::Risk));
    assert_eq!((d[3].qty, d[3].binding), (0, SizingBound::Risk));
}

fn random_plans() -> impl Strategy<Value = Vec<TradePlan>> {
    proptest::collection::vec(
        (
            1.0..60.0f64,
            0.05..2.0f64,
            0.5..4.0f64,
            0.2..0.9f64,
            -0.5..1.0f64,
            0usize..3,
            1u32..6,
        ),
        1..12,
    )
    .prop_map(|rows| {
        rows.into_iter()
            .enumerate()
            .map(|(i, (e, r, rr, p, u, bucket, sym))| {
                let mut x = with_utility(plan(i as u64 + 1, sym, e, r, e + rr * r, p), u);
                x.bucket = [BucketId::Open, BucketId::LateMorning, BucketId::Afternoon][bucket];
                x
            })
            .collect()
    })
}

fn liqs() -> Vec<Liquidity> {
    (1..6)
        .map(|s| Liquidity {
            symbol: SymbolId(s),
            adv20: 200_000.0 * f64::from(s),
            avg_minute_volume: 2_000.0,
            ask: None,
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]
    #[test]
    fn budgets_hold_in_aggregate_and_order_does_not_matter(
        plans in random_plans(),
        cash in 5_000.0..120_000.0f64,
        slots in 1u32..6,
        seed in any::<u64>(),
    ) {
        let mut pol = policy();
        pol.max_open_positions = slots;
        let b = buckets(100_000.0);
        let v = view(cash, 100_000.0, &b);
        let refs: Vec<&TradePlan> = plans.iter().collect();
        let l = liqs();
        let d = allocate(&refs, &v, &l, &pol, samples::ts());
        prop_assert_eq!(d.len(), plans.len());

        let mut spent = Money::ZERO;
        let mut risk = Money::ZERO;
        let mut by_bucket = std::collections::BTreeMap::new();
        let mut symbols = std::collections::BTreeSet::new();
        for x in d.iter().filter(|x| x.qty > 0) {
            let p = plans.iter().find(|p| p.id == x.plan).unwrap();
            let cost = Money::from_micros(unit_cost(&p.entry, None, &pol).unwrap() * x.qty);
            spent += cost;
            risk += x.risk;
            *by_bucket.entry(p.bucket).or_insert(Money::ZERO) += cost;
            symbols.insert(p.symbol);
            prop_assert!(x.notional >= Money::from_dollars(pol.min_notional));
        }
        prop_assert!(spent <= v.available());
        prop_assert!(risk <= v.frac_of_equity(pol.max_open_risk));
        prop_assert!(symbols.len() <= slots as usize);
        for (id, used) in by_bucket {
            prop_assert!(used <= v.bucket(id).unwrap().envelope);
        }
        // Utility order.
        for w in d.windows(2) {
            prop_assert!(w[0].utility > w[1].utility || (w[0].utility == w[1].utility && w[0].plan < w[1].plan));
        }

        // Shuffle the plans and the liquidity rows deterministically from the seed.
        let mut shuffled = refs.clone();
        let mut ls = l.clone();
        let mut s = seed;
        for i in (1..shuffled.len()).rev() {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            shuffled.swap(i, (s >> 33) as usize % (i + 1));
        }
        ls.reverse();
        prop_assert_eq!(allocate(&shuffled, &v, &ls, &pol, samples::ts()), d);
    }
}
