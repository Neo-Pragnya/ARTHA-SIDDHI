//! Gate table (docs/09 §7): one case per code that fails only that code, one case that passes
//! everything, checks in the fixed order; plus manual orders, exits and gate memory.
#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::semicolon_if_nothing_returned,
    clippy::items_after_statements
)]

mod common;

use artha_core::prelude::*;
use artha_risk::{ExitOrder, ManualEntry, ORDER_RATE_WINDOW_MS};
use common::{Scene, at, usd};

type Mutation = fn(&mut Scene);

fn open_bucket(s: &mut Scene) -> &mut BucketState {
    s.buckets.iter_mut().find(|b| b.id == BucketId::Open).unwrap()
}

/// One mutation per code, each breaking only that check.
fn table() -> Vec<(RiskCode, Mutation)> {
    use RiskCode as K;
    vec![
        (K::EnvironmentRefused, |s| s.env = Environment::Live),
        (K::KillSwitch, |s| {
            s.state.engage("test", s.now);
        }),
        (K::DailyLossLimit, |s| {
            s.equity_at_open = usd(102_000.0); // −1.96% on the day, drawdown 1.96%
            s.peak = usd(102_000.0);
        }),
        (K::DrawdownLimit, |s| s.peak = usd(110_000.0)),
        (K::StaleData, |s| s.features_ts = Some(s.now.plus_minutes(-10))),
        (K::Halted, |s| s.halted = true),
        (K::OutsideSession, |s| s.session = Session::Pre),
        (K::BucketClosed, |s| s.bucket = Some(BucketId::LateMorning)),
        (K::SideNotAllowed, |s| s.plan.side = Side::Short),
        (K::PriceBelowMin, |s| s.policy.min_price = 20.0),
        (K::PumpRisk, |s| s.pump = Some(75.0)),
        (K::EventRestricted, |s| {
            let mut c = artha_core::samples::catalyst(1);
            c.kind = CatalystKind::Offering;
            c.ts = s.now.plus_minutes(-60);
            s.catalysts.push(c);
        }),
        (K::ZeroQuantity, |s| s.alloc.qty = 0),
        (K::InvalidStop, |s| s.plan.stop_px = 10.59),
        (K::InsufficientCash, |s| {
            s.cash.reserved = s.cash.settled - usd(500.0)
        }),
        (K::BucketEnvelope, |s| {
            let b = open_bucket(s);
            b.used = b.envelope - usd(500.0);
        }),
        (K::PositionCap, |s| s.policy.max_position_frac = 0.01),
        (K::SymbolConcentration, |s| s.policy.max_symbol_frac = 0.01),
        (K::SectorCap, |s| s.policy.max_sector_frac = 0.01),
        (K::GrossExposure, |s| s.policy.max_gross_frac = 0.01),
        (K::MaxOpenPositions, |s| s.policy.max_open_positions = 0),
        (K::OpenRisk, |s| s.policy.max_open_risk = 0.0001),
        (K::LiquidityCap, |s| s.adv20 = 10_000.0),
        (K::SpreadWide, |s| s.policy.max_spread_bps = 10.0),
        (K::OrderRate, |s| s.policy.max_orders_per_min = 0),
        (K::DuplicateIntent, |s| {
            let key = s.key.clone();
            s.state.mark_seen(&key);
        }),
        (K::OvernightNotAllowed, |s| s.plan.expiry = at(15, 55)),
    ]
}

#[test]
fn base_case_passes_every_check_in_the_fixed_order() {
    let mut s = Scene::base();
    let d = s.eval_plan();
    assert!(d.approved, "failed: {:?}", d.failed());
    let codes: Vec<RiskCode> = d.checks.iter().map(|c| c.code).collect();
    assert_eq!(codes, RiskCode::ALL.to_vec());
    assert_eq!(d.subject, RiskSubject::Plan { plan: PlanId(1) });
    assert_eq!((d.id, d.policy_version, d.as_of), (DecisionId(1), 1, s.now));
    let cash = d
        .checks
        .iter()
        .find(|c| c.code == RiskCode::InsufficientCash)
        .unwrap();
    assert_eq!(
        (cash.value, cash.limit),
        (1_065.3, 100_000.0),
        "100 × 10.60 × 1.005"
    );
}

#[test]
fn each_code_fails_alone() {
    let cases = table();
    assert_eq!(
        cases.iter().map(|c| c.0).collect::<Vec<_>>(),
        RiskCode::ALL.to_vec(),
        "one case per code"
    );
    for (code, mutate) in cases {
        let mut s = Scene::base();
        mutate(&mut s);
        let d = s.eval_plan();
        assert!(!d.approved, "{code:?}");
        assert_eq!(d.failed(), vec![code], "{code:?}");
        assert_eq!(d.checks.len(), RiskCode::ALL.len(), "{code:?}: every check runs");
    }
}

#[test]
fn zero_quantity_names_the_bound_that_reached_zero() {
    let mut s = Scene::base();
    s.alloc.qty = 0;
    s.alloc.binding = SizingBound::Bucket;
    let d = s.eval_plan();
    let zq = d
        .checks
        .iter()
        .find(|c| c.code == RiskCode::ZeroQuantity)
        .unwrap();
    assert!(!zq.passed);
    assert_eq!(zq.binding, Some(SizingBound::Bucket));
    assert!(
        d.checks
            .iter()
            .filter(|c| c.code != RiskCode::ZeroQuantity)
            .all(|c| c.binding.is_none())
    );
    let mut ok = Scene::base();
    let d = ok.eval_plan();
    assert!(
        d.checks.iter().all(|c| c.binding.is_none()),
        "a funded plan carries no zero bound"
    );
}

#[test]
fn approval_marks_the_key_and_counts_an_order_rejection_does_not() {
    let mut s = Scene::base();
    s.halted = true;
    assert!(!s.eval_plan().approved);
    assert!(!s.state.seen(&s.key));
    assert_eq!(s.state.orders_in_window(s.now), 0);
    s.halted = false;
    let d = s.eval_plan();
    assert!(d.approved);
    assert_eq!(d.id, DecisionId(2));
    assert!(s.state.seen(&s.key));
    assert_eq!(s.state.orders_in_window(s.now), 1);
    let again = s.eval_plan();
    assert_eq!(
        again.failed(),
        vec![RiskCode::DuplicateIntent],
        "a duplicate key never passes twice"
    );
}

#[test]
fn order_rate_counts_the_last_sixty_seconds() {
    let mut s = Scene::base();
    for i in 0..30 {
        s.state.record_order(s.now.plus_ms(-59_000 + i));
    }
    assert_eq!(s.eval_plan().failed(), vec![RiskCode::OrderRate]);
    s.now = s.now.plus_ms(ORDER_RATE_WINDOW_MS);
    s.quote.as_mut().unwrap().ts = s.now;
    s.features_ts = Some(s.now);
    let d = s.eval_plan();
    assert!(d.approved, "{:?}", d.failed());
}

#[test]
fn existing_exposure_counts_toward_symbol_sector_slots_and_open_risk() {
    let mut s = Scene::base();
    s.hold(1, 900, 10.5, 10.0); // $9,450 in the same symbol, $450 at risk
    let d = s.eval_plan();
    assert_eq!(d.failed(), vec![RiskCode::SymbolConcentration]);
    let sym = d
        .checks
        .iter()
        .find(|c| c.code == RiskCode::SymbolConcentration)
        .unwrap();
    assert_eq!((sym.value, sym.limit), (10_510.0, 10_000.0));
    let risk = d.checks.iter().find(|c| c.code == RiskCode::OpenRisk).unwrap();
    assert_eq!(risk.value, 450.0 + 42.0);
    let slots = d
        .checks
        .iter()
        .find(|c| c.code == RiskCode::MaxOpenPositions)
        .unwrap();
    assert_eq!(slots.value, 1.0, "same symbol takes no new slot");

    let mut s = Scene::base();
    s.hold(0, 100, 50.0, 49.0);
    s.policy.max_open_positions = 1;
    assert_eq!(s.eval_plan().failed(), vec![RiskCode::MaxOpenPositions]);
}

#[test]
fn manual_buy_without_a_stop_fails_invalid_stop_only() {
    let mut s = Scene::base();
    let m = ManualEntry {
        symbol: SymbolId(1),
        side: OrderSide::Buy,
        qty: 100,
        kind: OrderKind::Limit { px: 10.6 },
        stop_px: None,
        bucket: None,
    };
    let d = s.eval_manual(m);
    assert_eq!(d.failed(), vec![RiskCode::InvalidStop]);
    assert_eq!(d.subject, RiskSubject::Manual { symbol: SymbolId(1) });
    s.key = "run_aaaaaaaaaaab:m:entry:2".into();
    let ok = s.eval_manual(ManualEntry {
        stop_px: Some(10.2),
        ..m
    });
    assert!(ok.approved, "{:?}", ok.failed());
    let short = s.eval_manual(ManualEntry {
        side: OrderSide::Sell,
        stop_px: Some(10.2),
        ..m
    });
    assert!(short.failed().contains(&RiskCode::SideNotAllowed));
}

#[test]
fn exits_run_four_checks_and_ignore_limits_and_the_kill_switch() {
    let mut s = Scene::base();
    s.hold(1, 200, 10.5, 10.0);
    s.state.engage("drawdown", s.now);
    s.peak = usd(120_000.0);
    s.equity_at_open = usd(110_000.0);
    s.halted = true;
    s.session = Session::Closed;
    s.key = "run_aaaaaaaaaaab:1:exit:1".into();
    let exit = ExitOrder {
        symbol: SymbolId(1),
        side: OrderSide::Sell,
        qty: 200,
    };
    let d = s.eval_exit(exit);
    let codes: Vec<RiskCode> = d.checks.iter().map(|c| c.code).collect();
    use RiskCode as K;
    assert_eq!(
        codes,
        vec![
            K::EnvironmentRefused,
            K::Halted,
            K::SideNotAllowed,
            K::DuplicateIntent
        ]
    );
    assert!(d.approved, "{:?}", d.failed());
    assert_eq!(d.checks[1].value, 1.0, "halted: queued, not refused");
    assert_eq!(d.subject, RiskSubject::Exit { symbol: SymbolId(1) });

    s.key = "run_aaaaaaaaaaab:1:exit:2".into();
    let too_big = s.eval_exit(ExitOrder { qty: 201, ..exit });
    assert_eq!(
        too_big.failed(),
        vec![K::SideNotAllowed],
        "must reduce the position"
    );
    let buy = s.eval_exit(ExitOrder {
        side: OrderSide::Buy,
        ..exit
    });
    assert_eq!(buy.failed(), vec![K::SideNotAllowed]);
    s.env = Environment::Live;
    assert_eq!(s.eval_exit(exit).failed(), vec![K::EnvironmentRefused]);
    s.env = Environment::Paper;
    s.key = "run_aaaaaaaaaaab:1:exit:1".into();
    assert_eq!(s.eval_exit(exit).failed(), vec![K::DuplicateIntent]);
}

#[test]
fn market_entry_needs_a_quote() {
    let mut s = Scene::base();
    s.plan.entry = EntrySpec::Market;
    let d = s.eval_plan();
    assert!(d.approved, "{:?}", d.failed());
    let cash = d
        .checks
        .iter()
        .find(|c| c.code == RiskCode::InsufficientCash)
        .unwrap();
    assert_eq!(cash.value, 1_056.255, "100 × ask 10.51 × 1.005");
    s.quote = None;
    s.key.push('x');
    let d = s.eval_plan();
    for code in [
        RiskCode::StaleData,
        RiskCode::PriceBelowMin,
        RiskCode::InsufficientCash,
        RiskCode::SpreadWide,
    ] {
        assert!(d.failed().contains(&code), "{code:?}");
    }
}

#[test]
fn power_hour_has_no_entries_after_its_cutoff() {
    let mut s = Scene::base();
    s.bucket = Some(BucketId::PowerHour);
    s.plan.bucket = BucketId::PowerHour;
    s.now = at(15, 39);
    s.plan.expiry = at(15, 45);
    s.quote.as_mut().unwrap().ts = s.now;
    s.features_ts = Some(s.now);
    let d = s.eval_plan();
    assert!(d.approved, "{:?}", d.failed());
    s.now = at(15, 40);
    s.quote.as_mut().unwrap().ts = s.now;
    s.features_ts = Some(s.now);
    s.key.push('x');
    assert_eq!(
        s.eval_plan().failed(),
        vec![RiskCode::BucketClosed],
        "no entries after 15:40"
    );
}

#[test]
fn allocator_and_gate_agree_at_the_bucket_and_cash_boundaries() {
    use artha_portfolio::{Liquidity, entry_kind, reservation_amount, size_plan};
    for market in [false, true] {
        for cash_bound in [false, true] {
            let mut s = Scene::base();
            s.plan.outcome.p_target.lo = 0.6;
            if market {
                s.plan.entry = EntrySpec::Market;
            }
            if cash_bound {
                s.cash.reserved = s.cash.settled - usd(3_333.0);
            } else {
                let b = open_bucket(&mut s);
                b.used = b.envelope - usd(3_333.0);
            }
            let liq = Liquidity {
                symbol: SymbolId(1),
                adv20: 1_000_000.0,
                avg_minute_volume: 10_000.0,
                ask: s.quote.map(|q| q.ask),
            };
            let alloc = size_plan(&s.plan, &s.pf(), &liq, &s.policy);
            let bound = if cash_bound {
                SizingBound::Cash
            } else {
                SizingBound::Bucket
            };
            assert_eq!(alloc.binding, bound, "market {market}");
            let reserve =
                reservation_amount(&entry_kind(&s.plan.entry), alloc.qty, liq.ask, &s.policy).unwrap();
            assert!(reserve <= usd(3_333.0), "the reservation fits the room");
            s.alloc = alloc;
            let d = s.eval_plan();
            assert!(d.approved, "market {market}: {:?}", d.failed());
            s.alloc.qty += 1;
            s.key.push('+');
            let code = if cash_bound {
                RiskCode::InsufficientCash
            } else {
                RiskCode::BucketEnvelope
            };
            assert_eq!(
                s.eval_plan().failed(),
                vec![code],
                "market {market}: one more share does not fit"
            );
        }
    }
}
