//! Kill switch and loss limits (docs/09 §5, §7): drawdown past the limit cancels entries and
//! flattens; exits still pass the gate.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use artha_core::prelude::*;
use artha_core::samples;
use artha_portfolio::{EntryMeta, Portfolio, PortfolioView, reservation_amount};
use artha_risk::{
    ExitOrder, GateInput, GateState, GateSubject, LimitAction, MarketView, check_limits, engage_kill,
    evaluate, invariant_failed,
};
use common::usd;

/// A $100k account holding 1,000 shares bought at $20 and one working entry of 100 shares at $19.
fn book(policy: &Policy) -> Portfolio {
    let t = samples::ts();
    let next = UsEquityCalendar.next_trading_day(samples::day());
    let mut pf = Portfolio::open(usd(100_000.0), t, policy);
    let meta = EntryMeta::manual(BucketId::Open, Some(19.0), RegimeState::Chop);
    let mut buy = samples::intent();
    buy.qty = 1_000;
    buy.kind = OrderKind::Limit { px: 20.0 };
    pf.accept_entry(&buy, meta.clone(), usd(20_000.0), t).unwrap();
    let fill = Fill {
        id: FillId(1),
        order: OrderId(1),
        symbol: SymbolId(1),
        side: OrderSide::Buy,
        qty: 1_000,
        px: 20.0,
        fees: Money::ZERO,
        ts: t,
        ref_px: 20.0,
        slippage_bps: 0.0,
    };
    pf.apply_fill(&fill, &buy, next, None).unwrap();
    let mut second = samples::intent();
    second.id = IntentId(2);
    second.kind = OrderKind::Limit { px: 19.0 };
    let r = reservation_amount(&second.kind, second.qty, None, policy).unwrap();
    pf.accept_entry(&second, meta, r, t).unwrap();
    pf
}

fn market(now: Ts, universe: &Universe) -> MarketView<'_> {
    let day = samples::day();
    MarketView {
        now,
        day,
        bounds: UsEquityCalendar.session_bounds(day),
        session: Session::Regular,
        bucket: Some(BucketId::Open),
        quote: Some(Quote {
            ts: now,
            bid: 13.89,
            ask: 13.91,
            bid_sz: 100.0,
            ask_sz: 100.0,
        }),
        features_ts: Some(now),
        halted: false,
        pump_score: None,
        adv20: 5_000_000.0,
        catalysts: &[],
        catalysts_since: now,
        universe,
    }
}

fn plan_decision(
    pf: &PortfolioView<'_>,
    mkt: &MarketView<'_>,
    policy: &Policy,
    st: &mut GateState,
) -> RiskDecision {
    let mut plan = samples::plan();
    plan.id = PlanId(7);
    plan.entry = EntrySpec::Limit { px: 18.4 };
    plan.stop_px = 18.0;
    plan.symbol = SymbolId(0);
    let mut alloc = samples::allocation();
    alloc.plan = plan.id;
    alloc.qty = 30;
    let input = GateInput {
        env: Environment::Paper,
        key: "run:7:entry:1",
        subject: GateSubject::Plan {
            plan: &plan,
            alloc: &alloc,
        },
    };
    evaluate(&input, pf, mkt, policy, st)
}

#[test]
fn drawdown_past_the_limit_cancels_entries_and_flattens_and_exits_still_pass() {
    let policy = Policy::default();
    let universe = samples::universe();
    let mut pf = book(&policy);
    let mut st = GateState::new();
    let now = samples::ts().plus_minutes(5);
    assert_eq!(
        check_limits(&pf.view(now), &policy, samples::day(), now, &mut st),
        vec![]
    );

    pf.mark(SymbolId(1), 13.9); // −$6,100: drawdown 6.1%, day −6.1%
    let actions = check_limits(&pf.view(now), &policy, samples::day(), now, &mut st);
    assert_eq!(actions.len(), 4, "{actions:?}");
    assert_eq!(actions[0], LimitAction::EntriesBlocked { day: samples::day() });
    assert_eq!(actions[1], LimitAction::CancelWorkingEntries);
    assert!(matches!(&actions[2], LimitAction::KillEngaged { reason } if reason.contains("drawdown")));
    assert_eq!(actions[3], LimitAction::FlattenAll);
    assert!(st.kill().is_engaged());
    assert!(
        check_limits(&pf.view(now), &policy, samples::day(), now, &mut st).is_empty(),
        "once only"
    );

    // The engine carries the actions out: cancel the working entry, flatten through the gate.
    let mkt = market(now, &universe);
    let entry = plan_decision(&pf.view(now), &mkt, &policy, &mut st);
    assert!(!entry.approved);
    for code in [
        RiskCode::KillSwitch,
        RiskCode::DailyLossLimit,
        RiskCode::DrawdownLimit,
    ] {
        assert!(entry.failed().contains(&code), "{code:?}");
    }
    pf.close_entry(IntentId(2), now);
    let exit = GateInput {
        env: Environment::Paper,
        key: "run:m:exit:1",
        subject: GateSubject::Exit(ExitOrder {
            symbol: SymbolId(1),
            side: OrderSide::Sell,
            qty: 1_000,
        }),
    };
    let d = evaluate(&exit, &pf.view(now), &mkt, &policy, &mut st);
    assert!(
        d.approved,
        "exits pass with the kill switch engaged: {:?}",
        d.failed()
    );
    let mut sell = samples::intent();
    sell.id = IntentId(3);
    sell.side = OrderSide::Sell;
    sell.qty = 1_000;
    sell.role = OrderRole::Exit;
    sell.decision = d.id;
    let fill = Fill {
        id: FillId(2),
        order: OrderId(3),
        symbol: SymbolId(1),
        side: OrderSide::Sell,
        qty: 1_000,
        px: 13.89,
        fees: fill_fees(OrderSide::Sell, 13.89, 1_000, &policy.exec),
        ts: now,
        ref_px: 13.9,
        slippage_bps: 0.0,
    };
    let next = UsEquityCalendar.next_trading_day(samples::day());
    let trade = pf
        .apply_fill(&fill, &sell, next, Some(ExitReason::Kill))
        .unwrap()
        .unwrap();
    assert_eq!(trade.exit_reason, ExitReason::Kill);
    assert!(pf.positions().all().is_empty() && pf.working().is_empty());
    pf.check_invariants().unwrap();

    // Disarming does not re-engage on the same breach, but entries stay refused by the limits.
    assert!(st.disarm());
    assert_eq!(
        check_limits(&pf.view(now), &policy, samples::day(), now, &mut st),
        vec![]
    );
    let after = plan_decision(&pf.view(now), &mkt, &policy, &mut st);
    assert!(!after.failed().contains(&RiskCode::KillSwitch));
    assert!(after.failed().contains(&RiskCode::DrawdownLimit));
}

#[test]
fn daily_loss_blocks_entries_for_the_session_only() {
    let policy = Policy::default();
    let universe = samples::universe();
    let mut pf = book(&policy);
    let mut st = GateState::new();
    let now = samples::ts().plus_minutes(5);
    pf.mark(SymbolId(1), 18.0); // −$2,000: −2% on the day, drawdown 2%
    let actions = check_limits(&pf.view(now), &policy, samples::day(), now, &mut st);
    assert_eq!(
        actions,
        vec![
            LimitAction::EntriesBlocked { day: samples::day() },
            LimitAction::CancelWorkingEntries
        ]
    );
    assert!(!st.kill().is_engaged());
    pf.mark(SymbolId(1), 20.5); // recovers, still blocked for the day
    let d = plan_decision(&pf.view(now), &market(now, &universe), &policy, &mut st);
    assert_eq!(d.failed(), vec![RiskCode::DailyLossLimit]);
    assert!(st.entries_blocked(samples::day()));
    assert!(!st.entries_blocked(UsEquityCalendar.next_trading_day(samples::day())));
}

#[test]
fn console_engage_and_invariant_failure() {
    let policy = Policy {
        flatten_on_kill: false,
        ..Policy::default()
    };
    let mut st = GateState::new();
    let t = samples::ts();
    let a = engage_kill(&mut st, "console", t, &policy);
    assert_eq!(
        a,
        vec![
            LimitAction::KillEngaged {
                reason: "console".into()
            },
            LimitAction::CancelWorkingEntries
        ]
    );
    assert_eq!(engage_kill(&mut st, "again", t, &policy), vec![]);
    assert_eq!(
        st.kill(),
        &KillState::Engaged {
            reason: "console".into(),
            at: t
        }
    );
    st.disarm();
    let b = invariant_failed(&mut st, "reserved exceeds settled", t);
    assert_eq!(b.len(), 2);
    assert!(matches!(st.kill(), KillState::Engaged { reason, .. } if reason.contains("invariant")));
}

/// WP-33 item 9 (docs/09 §5): both loss checks state a loss as a positive fraction against a positive
/// limit and pass when `value ≤ limit`; the limit actions trigger only past the limit.
#[test]
fn loss_checks_are_positive_fractions_that_pass_at_the_limit() {
    let policy = Policy {
        max_daily_loss: 0.01,
        ..Policy::default()
    };
    let universe = samples::universe();
    let mut pf = book(&policy);
    let now = samples::ts().plus_minutes(5);
    let check = |d: &RiskDecision, code: RiskCode| *d.checks.iter().find(|c| c.code == code).unwrap();

    // −$1,000 on $100,000 at the open: exactly the 1% limit.
    pf.mark(SymbolId(1), 19.0);
    let mut st = GateState::new();
    assert_eq!(
        check_limits(&pf.view(now), &policy, samples::day(), now, &mut st),
        vec![]
    );
    let d = plan_decision(&pf.view(now), &market(now, &universe), &policy, &mut st);
    let daily = check(&d, RiskCode::DailyLossLimit);
    assert!(daily.passed, "{daily:?}");
    assert!(
        (daily.value - 0.01).abs() < 1e-12 && (daily.limit - 0.01).abs() < 1e-12,
        "{daily:?}"
    );
    let dd = check(&d, RiskCode::DrawdownLimit);
    assert!(
        dd.passed && dd.value > 0.0 && (dd.limit - policy.max_drawdown).abs() < 1e-15,
        "{dd:?}"
    );

    // One cent more per share: past the limit.
    pf.mark(SymbolId(1), 18.99);
    let mut st = GateState::new();
    let d = plan_decision(&pf.view(now), &market(now, &universe), &policy, &mut st);
    let daily = check(&d, RiskCode::DailyLossLimit);
    assert!(!daily.passed && daily.value > daily.limit, "{daily:?}");
    assert_eq!(
        check_limits(&pf.view(now), &policy, samples::day(), now, &mut st),
        vec![
            LimitAction::EntriesBlocked { day: samples::day() },
            LimitAction::CancelWorkingEntries
        ]
    );

    // An up day is a negative loss.
    pf.mark(SymbolId(1), 21.0);
    let mut st = GateState::new();
    let d = plan_decision(&pf.view(now), &market(now, &universe), &policy, &mut st);
    let daily = check(&d, RiskCode::DailyLossLimit);
    assert!(daily.passed && daily.value < 0.0, "{daily:?}");
}
