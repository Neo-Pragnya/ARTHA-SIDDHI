//! Determinism and look-ahead tests of docs/13 §3: double run, speed independence, shifted future and
//! truth isolation. Results are on a synthetic market.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::config::FutureSplice;
use artha_core::events::OutputEvent;
use artha_core::run::RunConfig;
use artha_engine::{
    OutputHasher, PaperSession, StepUnit, market_for, run_backtest, run_market, start_kernel,
};
use artha_market::MarketProvider;

#[test]
fn double_run_gives_the_same_hash_for_three_seeds() {
    for seed in [7, 11, 23] {
        let cfg = common::with_burn_in(common::trading_config(seed, 50, 5), 5);
        let a = run_backtest(&cfg).expect("run a");
        let b = run_backtest(&cfg).expect("run b");
        assert!(a.events > 0);
        assert_eq!(a.output_hash, b.output_hash, "seed {seed}");
        assert_eq!(a.events, b.events);
        assert_eq!(a.serialisation_errors, 0);
        assert_eq!(a.invariant_failures, Vec::<String>::new());
    }
}

fn paper_hash(cfg: &RunConfig, unit: Option<StepUnit>) -> (String, u64) {
    let mut s = PaperSession::new(cfg).expect("session");
    let mut out = Vec::new();
    match unit {
        Some(u) => while s.advance(u, &mut out) {},
        None => s.run_to_end(&mut out),
    }
    assert_eq!(out.len() as u64, s.events_emitted());
    (s.output_hash(), s.events_emitted())
}

#[test]
fn stepping_unit_does_not_change_the_hash() {
    let cfg = common::with_burn_in(common::trading_config(7, 30, 2), 2);
    let reference = run_backtest(&cfg).expect("run");
    for unit in [
        None,
        Some(StepUnit::Event),
        Some(StepUnit::Minute),
        Some(StepUnit::Scan),
        Some(StepUnit::Bucket),
        Some(StepUnit::Session),
    ] {
        let (h, n) = paper_hash(&cfg, unit);
        assert_eq!(h, reference.output_hash, "{unit:?}");
        assert_eq!(n, reference.events, "{unit:?}");
    }
}

#[test]
fn mixed_stepping_with_reads_between_steps_does_not_change_the_hash() {
    let cfg = common::trading_config(7, 30, 2);
    let reference = run_backtest(&cfg).expect("run");
    let mut s = PaperSession::new(&cfg).expect("session");
    let mut out = Vec::new();
    let units = [
        StepUnit::Minute,
        StepUnit::Scan,
        StepUnit::Event,
        StepUnit::Bucket,
    ];
    let mut i = 0;
    while s.advance(units[i % units.len()], &mut out) {
        let v = s.view();
        let _ = (
            v.positions().len(),
            v.candidates().len(),
            v.equity(),
            v.working_orders().len(),
        );
        i += 1;
    }
    assert_eq!(s.output_hash(), reference.output_hash);
}

/// Hash of the outputs of every input step with `ts <= cut`, and of the whole run.
fn hashes_around(cfg: &RunConfig, cut: artha_core::time::Ts) -> (String, String) {
    let mut market = market_for(cfg).expect("market");
    let mut k = start_kernel(cfg, &mut market).expect("kernel");
    let (mut prefix, mut full) = (OutputHasher::new(), OutputHasher::new());
    let mut buf: Vec<OutputEvent> = Vec::new();
    while let Some(session) = market.next_session() {
        for ev in &session.events {
            buf.clear();
            k.step(ev, &mut buf);
            if ev.ts() <= cut {
                prefix.update_all(&buf);
            }
            full.update_all(&buf);
        }
    }
    (prefix.hex(), full.hex())
}

#[test]
fn a_different_future_leaves_the_output_prefix_unchanged() {
    let base = common::with_burn_in(common::trading_config(7, 30, 3), 3);
    let day = UsEquityCalendar.next_trading_day(base.start_day);
    let minute = 120;
    let mut spliced = base.clone();
    spliced.market.future_splice = Some(FutureSplice {
        day,
        minute,
        seed: 999,
    });
    let spliced = spliced.with_hash().expect("hash");
    let cut = UsEquityCalendar
        .session_bounds(day)
        .open
        .plus_minutes(i64::from(minute));
    let (pa, fa) = hashes_around(&base, cut);
    let (pb, fb) = hashes_around(&spliced, cut);
    assert_eq!(pa, pb, "an output before the splice depends on the future");
    assert_ne!(fa, fb, "the splice changed nothing; the test proves nothing");
}

#[test]
fn output_is_identical_with_truth_generation_disabled() {
    let cfg = common::with_burn_in(common::trading_config(7, 30, 2), 2);
    let with = run_backtest(&cfg).expect("run");
    let mut market = market_for(&cfg).expect("market");
    market.set_truth_enabled(false);
    let without = run_market(&cfg, market, |_| {}).expect("run");
    assert_eq!(with.output_hash, without.output_hash);
    assert!(without.truth.iter().all(|t| t.symbols.is_empty()));
}

#[test]
fn kernel_sources_never_name_truth_types() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let mut stack = vec![std::path::PathBuf::from(root)];
    let mut checked = 0;
    while let Some(p) = stack.pop() {
        for e in std::fs::read_dir(&p).expect("dir") {
            let path = e.expect("entry").path();
            if path.is_dir() {
                // The drivers keep truth beside the kernel for the store; the kernel never sees it.
                if !path.ends_with("drivers") {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|x| x == "rs") {
                let src = std::fs::read_to_string(&path).expect("read");
                assert!(
                    !src.to_lowercase().contains("truth"),
                    "{} mentions truth",
                    path.display()
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 10);
}
