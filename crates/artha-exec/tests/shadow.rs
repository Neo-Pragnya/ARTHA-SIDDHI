//! The shadow tracker (docs/10 §6): scenarios, and agreement with the broker for one share.
#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::many_single_char_names,
    clippy::assert_is_empty,
    clippy::type_complexity
)]

mod common;

use artha_core::prelude::*;
use artha_core::samples;
use artha_exec::{Broker, BrokerEvent, NoImpact, PaperBroker, ShadowTracker};
use common::{SYM, assert_px, bar, bracket, quote, t};
use proptest::prelude::*;

const RPS: f64 = 0.2;

fn plan(entry: EntrySpec, stop: f64, target: f64, expiry: i64, time_stop: i64) -> TradePlan {
    TradePlan {
        id: PlanId(1),
        symbol: SYM,
        created: t(0),
        entry,
        stop_px: stop,
        targets: vec![Target {
            px: target,
            frac: 1.0,
        }],
        expiry: t(expiry),
        time_stop: t(time_stop),
        r_per_share: RPS,
        ..samples::plan()
    }
}

/// Runs the tracker over `bars` (minute 1, 2, …) and returns the first resolution.
fn run(p: &TradePlan, bars: &[Bar]) -> Option<PlanResolution> {
    let mut sh = ShadowTracker::new(ExecConfig::default());
    sh.on_minute(t(0), &[], &[(SYM, quote(10.0, 0.01))], &mut Vec::new());
    assert!(sh.track(p, t(0)));
    let mut out = Vec::new();
    for (k, b) in bars.iter().enumerate() {
        sh.on_minute(
            t(k as i64 + 1),
            &[(SYM, *b)],
            &[(SYM, quote(b.c, 0.01))],
            &mut out,
        );
        if let Some(r) = out.first() {
            assert_eq!(sh.open(), 0);
            return Some(*r);
        }
    }
    None
}

fn neutral() -> Bar {
    bar(10.0, 10.10, 9.90, 10.05, 10_000.0)
}

#[test]
fn target_reached_first() {
    let p = plan(EntrySpec::Market, 9.80, 10.50, 5, 30);
    let r = run(&p, &[neutral(), bar(10.40, 10.55, 10.35, 10.50, 10_000.0)]).unwrap();
    assert_eq!(
        (r.outcome, r.entered, r.resolved),
        (ShadowOutcome::Target, Some(t(1)), t(2))
    );
    assert_px(r.r, (10.50 - 10.01) / RPS, "r");
    assert_px(r.mae_r, (10.01 - 9.90) / RPS, "mae");
    assert_px(r.mfe_r, (10.55 - 10.01) / RPS, "mfe");
}

#[test]
fn stop_and_target_in_one_bar_is_a_stop() {
    let p = plan(EntrySpec::Market, 9.80, 10.50, 5, 30);
    let r = run(&p, &[neutral(), bar(10.0, 10.60, 9.70, 10.0, 10_000.0)]).unwrap();
    assert_eq!(r.outcome, ShadowOutcome::Stop);
    // Stop exit 9.7851 rounded down to the tick for a sell: 9.78.
    assert_px(r.r, (9.78 - 10.01) / RPS, "r");
}

#[test]
fn entry_and_stop_in_one_bar_is_a_stop() {
    let p = plan(EntrySpec::Market, 9.80, 10.50, 5, 30);
    let r = run(&p, &[bar(10.0, 10.10, 9.70, 9.90, 10_000.0)]).unwrap();
    assert_eq!((r.outcome, r.resolved), (ShadowOutcome::Stop, t(1)));
}

#[test]
fn entry_and_target_in_one_bar_waits() {
    let p = plan(EntrySpec::Market, 9.80, 10.50, 5, 30);
    let r = run(
        &p,
        &[
            bar(10.0, 10.60, 9.95, 10.55, 10_000.0),
            bar(10.45, 10.60, 10.40, 10.55, 10_000.0),
        ],
    )
    .unwrap();
    assert_eq!((r.outcome, r.resolved), (ShadowOutcome::Target, t(2)));
}

#[test]
fn not_entered_by_expiry() {
    let p = plan(EntrySpec::Limit { px: 9.00 }, 8.80, 9.50, 3, 30);
    let r = run(&p, &[neutral(); 5]).unwrap();
    assert_eq!(
        (r.outcome, r.resolved, r.entered, r.r),
        (ShadowOutcome::NotEntered, t(3), None, 0.0)
    );
}

#[test]
fn timeout_sells_at_the_bid_of_the_close() {
    // The quote at each close is 10.05 ± 0.01: the one-share exit pays the half spread like the
    // broker's market exit (WP-44; before, the shadow exited at 10.05 and beat the broker).
    let p = plan(EntrySpec::Market, 9.80, 10.50, 5, 3);
    let r = run(&p, &[neutral(); 5]).unwrap();
    assert_eq!((r.outcome, r.resolved), (ShadowOutcome::Timeout, t(3)));
    assert_px(r.r, (10.04 - 10.01) / RPS, "r at the bid of the close");
}

#[test]
fn session_close_timeout_sells_at_the_bid_and_not_below_the_low() {
    let p = plan(EntrySpec::Market, 9.80, 10.50, 5, 30);
    let mut sh = ShadowTracker::new(ExecConfig::default());
    sh.on_minute(t(0), &[], &[(SYM, quote(10.0, 0.01))], &mut Vec::new());
    assert!(sh.track(&p, t(0)));
    let mut out = Vec::new();
    sh.on_minute(t(1), &[(SYM, neutral())], &[(SYM, quote(10.05, 0.01))], &mut out);
    // A wide quote at the last close: the bid 9.95 is below the bar's low 10.02, so the low is used.
    let last = bar(10.05, 10.08, 10.02, 10.05, 10_000.0);
    sh.on_minute(t(2), &[(SYM, last)], &[(SYM, quote(10.05, 0.10))], &mut out);
    assert_eq!(out.len(), 0);
    sh.on_session_close(t(3), &mut out);
    assert_eq!(out[0].outcome, ShadowOutcome::Timeout);
    assert_px(out[0].r, (10.02 - 10.01) / RPS, "r at the low");
}

#[test]
fn short_duplicate_and_targetless_plans_are_not_tracked() {
    let mut sh = ShadowTracker::new(ExecConfig::default());
    let p = plan(EntrySpec::Market, 9.80, 10.50, 5, 30);
    assert!(sh.track(&p, t(0)));
    assert!(!sh.track(&p, t(0)));
    assert!(!sh.track(
        &TradePlan {
            id: PlanId(2),
            side: Side::Short,
            ..p.clone()
        },
        t(0)
    ));
    assert!(!sh.track(
        &TradePlan {
            id: PlanId(3),
            targets: vec![],
            ..p.clone()
        },
        t(0)
    ));
    let mut out = Vec::new();
    sh.on_session_close(t(1), &mut out);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].outcome, ShadowOutcome::NotEntered);
}

#[test]
fn halted_bars_do_not_resolve() {
    let p = plan(EntrySpec::Market, 9.80, 10.50, 5, 30);
    let mut sh = ShadowTracker::new(ExecConfig::default());
    sh.track(&p, t(0));
    let mut out = Vec::new();
    sh.on_minute(t(1), &[(SYM, neutral())], &[], &mut out);
    sh.on_halt(&Halt {
        symbol: SYM,
        start: t(1),
        end: None,
        code: HaltCode::Volatility,
    });
    sh.on_minute(t(2), &[(SYM, bar(9.0, 9.1, 8.9, 9.0, 1000.0))], &[], &mut out);
    assert!(out.is_empty());
}

fn cents(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 500, ..ProptestConfig::default() })]

    #[test]
    fn shadow_matches_the_broker_for_one_share(
        moves in prop::collection::vec((-0.25..0.25f64, -0.25..0.25f64, 0.0..0.25f64, 0.0..0.25f64), 1..40),
        entry_kind in 0..3u8,
        off in -20..20i32,
        stop_off in 5..40i32,
        tgt_off in 5..60i32,
        expiry in 1..10i64,
        time_stop in 5..40i64,
        same_bar_stop in prop::bool::ANY,
    ) {
        let px = cents(10.0 + f64::from(off) / 100.0);
        let entry = match entry_kind {
            0 => EntrySpec::Market,
            1 => EntrySpec::Limit { px },
            _ => EntrySpec::StopLimit { trigger: px, limit: cents(px + 0.05) },
        };
        let p = plan(entry, cents(px - f64::from(stop_off) / 100.0), cents(px + f64::from(tgt_off) / 100.0), expiry, time_stop);
        let mut last = 10.0;
        let bars: Vec<Bar> = moves.iter().map(|&(gap, mv, up, dn)| {
            let o = cents((last + gap).max(1.0));
            let c = cents((o + mv).max(1.0));
            let b = bar(o, cents(o.max(c) + up), cents((o.min(c) - dn).max(0.5)), c, 1_000.0);
            last = c;
            b
        }).collect();
        let cfg = ExecConfig { same_bar_stop, ..ExecConfig::default() };
        let mut sh = ShadowTracker::new(cfg.clone());
        sh.on_minute(t(0), &[], &[(SYM, quote(10.0, 0.01))], &mut Vec::new());
        sh.track(&p, t(0));
        let mut res = None;
        for (k, b) in bars.iter().enumerate() {
            let mut out = Vec::new();
            sh.on_minute(t(k as i64 + 1), &[(SYM, *b)], &[(SYM, quote(b.c, 0.01))], &mut out);
            if let Some(r) = out.first() { res = Some(*r); break; }
        }
        let broker = broker_outcome(&p, &bars, ExecConfig { max_participation: 1.0, ..cfg });
        match (res, broker) {
            (None, None) => {}
            (Some(r), Some((outcome, ts, prices))) => {
                prop_assert_eq!(r.outcome, outcome);
                prop_assert_eq!(r.resolved, ts);
                if let Some((e, x)) = prices {
                    prop_assert!((r.r - (x - e) / RPS).abs() < 1e-9, "r {} vs broker {}", r.r, (x - e) / RPS);
                }
            }
            (a, b) => prop_assert!(false, "shadow {:?} vs broker {:?}", a, b),
        }
    }
}

/// What the broker says happened to a one-share bracket: outcome, time, and entry and exit prices.
fn broker_outcome(
    p: &TradePlan,
    bars: &[Bar],
    cfg: ExecConfig,
) -> Option<(ShadowOutcome, Ts, Option<(f64, f64)>)> {
    let mut br = PaperBroker::new(cfg);
    br.on_minute(t(0), &[], &[(SYM, quote(10.0, 0.01))], &NoImpact, &mut Vec::new());
    let kind = match p.entry {
        EntrySpec::Market => OrderKind::Market,
        EntrySpec::Limit { px } => OrderKind::Limit { px },
        EntrySpec::StopLimit { trigger, limit } => OrderKind::StopLimit { stop: trigger, limit },
    };
    let [e, s, _] = bracket(1, 1, kind, p.stop_px, p.targets[0].px).map(|i| br.submit(i, t(0)).id);
    br.set_expiry(e, p.expiry);
    let mut entry_px = None;
    for (k, b) in bars.iter().enumerate() {
        let ts = t(k as i64 + 1);
        let mut out = Vec::new();
        br.on_minute(ts, &[(SYM, *b)], &[(SYM, quote(b.c, 0.01))], &NoImpact, &mut out);
        for ev in &out {
            let BrokerEvent::Filled(f) = ev else { continue };
            if f.order == e {
                entry_px = Some(f.px);
            } else {
                let outcome = if f.order == s {
                    ShadowOutcome::Stop
                } else {
                    ShadowOutcome::Target
                };
                return Some((outcome, ts, Some((entry_px.unwrap(), f.px))));
            }
        }
        if entry_px.is_none() && ts >= p.expiry {
            return Some((ShadowOutcome::NotEntered, ts, None));
        }
        if entry_px.is_some() && ts >= p.time_stop {
            return Some((ShadowOutcome::Timeout, ts, None));
        }
    }
    None
}

#[test]
fn untrack_drops_a_plan_without_a_resolution_and_is_entered_follows_the_entry() {
    let p = plan(EntrySpec::Market, 9.80, 10.50, 5, 30);
    let mut tr = ShadowTracker::new(ExecConfig::default());
    assert!(tr.track(&p, t(0)));
    assert!(!tr.is_entered(p.id));
    let mut out = Vec::new();
    tr.on_minute(t(1), &[(SYM, neutral())], &[(SYM, quote(10.0, 0.01))], &mut out);
    assert!(out.is_empty());
    assert!(tr.is_entered(p.id), "a market entry fills on the first bar");
    assert!(tr.untrack(p.id));
    assert!(!tr.untrack(p.id));
    assert_eq!(tr.open(), 0);
    tr.on_session_close(t(2), &mut out);
    assert!(out.is_empty(), "an untracked plan is never resolved");
}
