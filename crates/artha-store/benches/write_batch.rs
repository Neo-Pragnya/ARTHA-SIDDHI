//! `write_batch_5000`: one transaction of 5,000 mixed output events (budget 100 ms).
#![allow(
    clippy::unwrap_used,
    clippy::cast_possible_wrap,
    clippy::cast_possible_truncation,
    clippy::many_single_char_names
)]

use std::hint::black_box;

use artha_core::prelude::*;
use artha_core::samples;
use artha_store::Writer;
use criterion::{Criterion, criterion_group, criterion_main};

/// 5,000 bodies with fresh ids starting after `base`: plans, orders, fills, ledger and inference.
fn bodies(base: u64) -> Vec<OutputBody> {
    let mut out = Vec::with_capacity(5_000);
    let mut k = base;
    while out.len() < 5_000 {
        k += 1;
        let sym = SymbolId((k % 200) as u32);
        let mut p = samples::plan();
        p.id = PlanId(k);
        p.symbol = sym;
        out.push(OutputBody::PlanProposed(p));
        let mut o = samples::order();
        o.id = OrderId(k);
        o.intent.plan = Some(PlanId(k));
        out.push(OutputBody::OrderUpdated(o));
        let mut f = samples::fill();
        f.id = FillId(k);
        f.order = OrderId(k);
        out.push(OutputBody::Filled(f));
        let mut l = samples::ledger_entry();
        l.seq = k;
        out.push(OutputBody::Ledger(l));
        let mut i = samples::inference();
        i.symbol = sym;
        i.as_of = Ts(samples::ts().0 + k as i64);
        out.push(OutputBody::InferenceUpdated(i));
    }
    out
}

fn bench(c: &mut Criterion) {
    let dir = tempfile::tempdir().unwrap();
    let mut w = Writer::open(dir.path().join("bench.db")).unwrap();
    let mut info = samples::run_info();
    info.config.mode = RunMode::Paper;
    info.last_seq = 0;
    w.create_run(&info).unwrap();
    let run = info.config.id.clone();
    let mut seq = 0_u64;
    let mut base = 0_u64;
    c.bench_function("write_batch_5000", |b| {
        b.iter_batched(
            || {
                let evs: Vec<OutputEvent> = bodies(base)
                    .into_iter()
                    .map(|body| {
                        seq += 1;
                        OutputEvent {
                            seq: EventSeq(seq),
                            ts: samples::ts(),
                            body,
                        }
                    })
                    .collect();
                base += 1_000;
                evs
            },
            |evs| black_box(w.apply(&run, &evs).unwrap()),
            criterion::BatchSize::LargeInput,
        );
    });
}

criterion_group! {
    name = benches;
    config = Criterion::default().sample_size(20);
    targets = bench
}
criterion_main!(benches);
