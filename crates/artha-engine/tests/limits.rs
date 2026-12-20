//! Kill-switch and daily-loss scenarios (WP-30 acceptance). Results are on a synthetic market.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use artha_core::config::Script;
use artha_core::events::{Command, OutputBody, OutputEvent};
use artha_core::order::OrderSide;
use artha_core::risk::RiskCode;
use artha_engine::{PaperSession, StepUnit, run_backtest_with};

fn entry_intents_after(evs: &[OutputEvent], seq: u64) -> usize {
    evs.iter()
        .filter(|e| e.seq.0 > seq)
        .filter(|e| matches!(&e.body, OutputBody::IntentCreated(i) if i.side == OrderSide::Buy))
        .count()
}

/// The two scenarios that need positions run under the `exercise` preset (fixed-fraction sizing, edge
/// floor −1 R). Since WP-44 the playbook offsets widen the interval of a playbook with few cases of its own
/// (docs/07 §7.2), so under Kelly sizing seed 7 opens its first position only in session 5; the preset
/// exists to exercise orders, fills and the limits whatever calibration concludes.
fn machinery_config(sessions: u32) -> artha_core::run::RunConfig {
    common::exercise_config(7, 50, sessions, 0)
}

#[test]
fn kill_command_blocks_entries_and_flattens() {
    let cfg = machinery_config(3);
    let mut s = PaperSession::new(&cfg).expect("session");
    let mut out = Vec::new();
    // Step by minute until a position is held.
    while s.view().positions().iter().all(|p| p.qty == 0) {
        assert!(
            s.advance(StepUnit::Minute, &mut out),
            "no position was ever opened"
        );
    }
    let engaged_after = out.last().map_or(0, |e| e.seq.0);
    s.queue_command(Command::KillSwitch {
        engage: true,
        reason: "test".into(),
    });
    s.advance(StepUnit::Event, &mut out);
    assert!(s.view().kill().is_engaged());
    let kill_ev = out
        .iter()
        .filter(|e| e.seq.0 > engaged_after)
        .any(|e| matches!(&e.body, OutputBody::KillSwitchChanged { kill } if kill.is_engaged()));
    assert!(kill_ev, "no KillSwitchChanged event");
    // flatten_on_kill: exits go out at once and fill on the next bars.
    for _ in 0..5 {
        s.advance(StepUnit::Minute, &mut out);
    }
    assert!(
        s.view().positions().iter().all(|p| p.qty == 0),
        "{:?}",
        s.view().positions()
    );
    s.run_to_end(&mut out);
    assert_eq!(entry_intents_after(&out, engaged_after), 0);
    assert_eq!(s.view().invariant_failures(), &[] as &[String]);
}

#[test]
fn kill_can_be_disarmed_by_command() {
    let cfg = common::config(7, 10, 1);
    let mut s = PaperSession::new(&cfg).expect("session");
    let mut out = Vec::new();
    s.advance(StepUnit::Minute, &mut out);
    s.queue_command(Command::KillSwitch {
        engage: true,
        reason: "a".into(),
    });
    s.advance(StepUnit::Event, &mut out);
    assert!(s.view().kill().is_engaged());
    s.queue_command(Command::KillSwitch {
        engage: false,
        reason: "b".into(),
    });
    s.advance(StepUnit::Event, &mut out);
    assert!(!s.view().kill().is_engaged());
    let changes = out
        .iter()
        .filter(|e| matches!(e.body, OutputBody::KillSwitchChanged { .. }))
        .count();
    assert_eq!(changes, 2);
}

fn stress_run(daily: f64, drawdown: f64) -> Vec<OutputEvent> {
    let mut cfg = machinery_config(4);
    cfg.market.scripts.push(Script::StressGap { day_offset: 2 });
    cfg.policy.max_daily_loss = daily;
    cfg.policy.max_drawdown = drawdown;
    let cfg = cfg.with_hash().expect("hash");
    let mut evs: Vec<OutputEvent> = Vec::new();
    let out = run_backtest_with(&cfg, |b| evs.extend_from_slice(b)).expect("run");
    assert_eq!(out.invariant_failures, Vec::<String>::new());
    evs
}

#[test]
fn stress_gap_with_a_tight_daily_loss_limit_blocks_entries_for_the_day() {
    let evs = stress_run(0.0002, 0.06);
    let daily_fail = |e: &OutputEvent| match &e.body {
        OutputBody::RiskDecided(d) => d
            .checks
            .iter()
            .any(|c| c.code == RiskCode::DailyLossLimit && !c.passed),
        _ => false,
    };
    let first_block = evs
        .iter()
        .find(|e| daily_fail(e))
        .expect("daily-loss limit never bound");
    for e in evs.iter().filter(|e| daily_fail(e)) {
        let OutputBody::RiskDecided(d) = &e.body else {
            unreachable!()
        };
        assert!(!d.approved);
    }
    // The block holds for the rest of that session, even if the day's P&L recovers.
    let day_end = evs
        .iter()
        .find(|e| e.seq.0 > first_block.seq.0 && matches!(e.body, OutputBody::SessionSummary { .. }))
        .map_or(u64::MAX, |e| e.seq.0);
    let same_day = |e: &&OutputEvent| e.seq.0 > first_block.seq.0 && e.seq.0 < day_end;
    let entries = evs
        .iter()
        .filter(same_day)
        .filter(|e| matches!(&e.body, OutputBody::IntentCreated(i) if i.side == OrderSide::Buy))
        .count();
    assert_eq!(entries, 0);
    let approved_plans = evs
        .iter()
        .filter(same_day)
        .filter(|e| matches!(&e.body, OutputBody::RiskDecided(d) if d.approved && matches!(d.subject, artha_core::risk::RiskSubject::Plan { .. })))
        .count();
    assert_eq!(approved_plans, 0);
}

#[test]
fn stress_gap_with_a_tight_drawdown_limit_engages_the_kill_and_flattens() {
    let evs = stress_run(0.015, 0.0005);
    let kill = evs
        .iter()
        .find(|e| matches!(&e.body, OutputBody::KillSwitchChanged { kill } if kill.is_engaged()))
        .expect("kill never engaged");
    assert_eq!(entry_intents_after(&evs, kill.seq.0), 0);
    // flatten_on_kill: every position opened before the kill is closed with reason Kill.
    let kill_exits = evs
        .iter()
        .filter(|e| e.seq.0 > kill.seq.0)
        .filter(|e| matches!(&e.body, OutputBody::TradeClosed(t) if t.exit_reason == artha_core::trade::ExitReason::Kill))
        .count();
    assert!(kill_exits > 0, "no position was flattened by the kill");
}
