//! Write speed, reopening an existing database and a reader running during writes (WP-16 acceptance).
#![allow(clippy::unwrap_used, clippy::assert_is_empty, clippy::many_single_char_names)]

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use artha_core::prelude::*;
use artha_core::samples;
use artha_store::{Page, PlanFilter, Reader, TradeFilter, Writer};
use common::{events, paper_run, realistic_bodies, temp_writer};

/// Budget of one 5,000-event batch (docs/plan WP-16). Debug builds are several times slower,
/// so the unoptimised test run checks a looser bound and prints the measured time.
const BUDGET: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(1_000)
} else {
    Duration::from_millis(100)
};

#[test]
fn a_batch_of_5000_events_is_written_within_budget() {
    let (_dir, mut w) = temp_writer();
    let run = paper_run(&mut w, 1);
    // Warm the statement cache with a small batch, as the steady state of a run would.
    w.apply(&run, &events(1, samples::ts(), realistic_bodies(50)))
        .unwrap();
    let mut best = Duration::MAX;
    let mut next = 51;
    for round in 0..3_u64 {
        let mut bodies = realistic_bodies(5_000 * (round as usize + 2));
        // Keep only fresh ids: the tail of a longer sequence.
        bodies.drain(..5_000 * (round as usize + 1));
        let batch = events(next, Ts(samples::ts().0 + round as i64), bodies);
        next += 5_000;
        let t0 = Instant::now();
        let stats = w.apply(&run, &batch).unwrap();
        best = best.min(t0.elapsed());
        assert_eq!(stats.applied, 5_000);
    }
    println!("5000-event batch: best of 3 = {best:?} (budget {BUDGET:?})");
    assert!(best < BUDGET, "5000-event batch took {best:?}");
    let r = w.reader().unwrap();
    assert_eq!(r.run(&run).unwrap().unwrap().last_seq, next - 1);
}

#[test]
fn reopening_keeps_data_and_progress() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("artha.db");
    let run = {
        let mut w = Writer::open(&path).unwrap();
        let run = paper_run(&mut w, 1);
        w.apply(&run, &samples::output_events()).unwrap();
        run
    };
    // Reopen the writer (migrations are a no-op) and continue the stream.
    let mut w = Writer::open(&path).unwrap();
    let n = samples::output_events().len() as u64;
    let mut t = samples::trade();
    t.id = TradeId(2);
    w.apply(
        &run,
        &events(
            n + 1,
            Ts(samples::ts().0 + 60_000),
            vec![OutputBody::TradeClosed(t)],
        ),
    )
    .unwrap();
    drop(w);
    let r = Reader::open(&path).unwrap();
    let info = r.run(&run).unwrap().unwrap();
    assert_eq!(info.last_seq, n + 1);
    assert_eq!(info.clock, Some(Ts(samples::ts().0 + 60_000)));
    assert_eq!(
        r.trades(&run, &TradeFilter::default(), &Page::default())
            .unwrap()
            .items
            .len(),
        2
    );
    assert_eq!(
        r.plans(&run, &PlanFilter::default(), &Page::default())
            .unwrap()
            .items
            .len(),
        1
    );
}

#[test]
fn a_reader_runs_concurrently_with_the_writer() {
    let (dir, mut w) = temp_writer();
    let run = paper_run(&mut w, 1);
    let path = dir.path().join("artha.db");
    let done = Arc::new(AtomicBool::new(false));
    let start = Arc::new(Barrier::new(2));
    let reader = {
        let (run, done, start) = (run.clone(), done.clone(), start.clone());
        std::thread::spawn(move || {
            let r = Reader::open(&path).unwrap();
            start.wait();
            let (mut reads, mut last_seen) = (0_u64, 0_u64);
            while !done.load(Ordering::Acquire) {
                let info = r.run(&run).unwrap().unwrap();
                // Readers see whole batches only, and never go backwards.
                assert!(info.last_seq >= last_seen);
                assert_eq!(info.last_seq % 500, 0, "a partial batch was visible");
                last_seen = info.last_seq;
                let page = r.plans(&run, &PlanFilter::default(), &Page::first(20)).unwrap();
                assert!(page.items.len() <= 20);
                reads += 1;
            }
            (reads, last_seen)
        })
    };
    start.wait();
    let all = realistic_bodies(500 * 40);
    for (i, chunk) in all.chunks(500).enumerate() {
        w.apply(&run, &events(1 + i as u64 * 500, samples::ts(), chunk.to_vec()))
            .unwrap();
    }
    done.store(true, Ordering::Release);
    let (reads, last_seen) = reader.join().unwrap();
    println!("reader completed {reads} reads during 40 writes; last seen seq {last_seen}");
    assert!(reads > 0);
    assert_eq!(w.reader().unwrap().run(&run).unwrap().unwrap().last_seq, 20_000);
}
