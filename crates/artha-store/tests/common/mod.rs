//! Shared helpers of the store's integration tests.
#![allow(dead_code, clippy::unwrap_used, clippy::many_single_char_names)]

use artha_core::prelude::*;
use artha_core::samples;
use artha_store::Writer;
use tempfile::TempDir;

/// A fresh database in a temporary directory (kept alive by the returned guard).
pub fn temp_writer() -> (TempDir, Writer) {
    let dir = tempfile::tempdir().unwrap();
    let w = Writer::open(dir.path().join("artha.db")).unwrap();
    (dir, w)
}

/// A new run record with id `run_<n>`, the given mode, no progress yet.
pub fn run_info(n: u64, mode: RunMode, created_wall: &str) -> RunInfo {
    let mut config = samples::run_config();
    config.id = RunId::from_u64(n);
    config.mode = mode;
    config.env = if mode == RunMode::Paper {
        Environment::Paper
    } else {
        Environment::Backtest
    };
    config.seed = n;
    config.label = Some(format!("run {n}"));
    RunInfo {
        config,
        status: RunStatus::Created,
        created_wall: created_wall.to_owned(),
        clock: None,
        sessions_done: 0,
        last_seq: 0,
        burn_in: None,
        truth_revealed: false,
    }
}

/// Creates a paper run and returns its id.
pub fn paper_run(w: &mut Writer, n: u64) -> RunId {
    let info = run_info(n, RunMode::Paper, "2026-12-19T10:00:00.000Z");
    w.create_run(&info).unwrap();
    info.config.id
}

/// Numbers events from `first_seq` at time `ts`.
pub fn events(first_seq: u64, ts: Ts, bodies: Vec<OutputBody>) -> Vec<OutputEvent> {
    bodies
        .into_iter()
        .enumerate()
        .map(|(i, body)| OutputEvent {
            seq: EventSeq(first_seq + i as u64),
            ts,
            body,
        })
        .collect()
}

/// A plan with the given id, symbol, strategy, bucket and status.
pub fn plan(id: u64, symbol: u32, strategy: &str, bucket: BucketId, status: PlanStatus) -> TradePlan {
    let mut p = samples::plan();
    p.id = PlanId(id);
    p.symbol = SymbolId(symbol);
    strategy.clone_into(&mut p.strategy.id);
    p.bucket = bucket;
    p.status = status;
    p.created = Ts(samples::ts().0 + id as i64 * 60_000);
    p
}

/// A realistic mix of `n` event bodies with unique ids: per plan, a plan, allocation, decision,
/// order, fill, ledger entry, position, inference and an abstention; a trade every fifth plan.
pub fn realistic_bodies(n: usize) -> Vec<OutputBody> {
    let mut out = Vec::with_capacity(n);
    let mut k: u64 = 0;
    while out.len() < n {
        k += 1;
        let sym = (k % 200) as u32;
        out.push(OutputBody::PlanProposed(plan(
            k,
            sym,
            "orb_breakout",
            BucketId::Open,
            PlanStatus::Proposed,
        )));
        let mut a = samples::allocation();
        a.plan = PlanId(k);
        out.push(OutputBody::AllocationDecided(a));
        let mut d = samples::risk_decision();
        d.id = DecisionId(k);
        d.subject = RiskSubject::Plan { plan: PlanId(k) };
        out.push(OutputBody::RiskDecided(d));
        let mut o = samples::order();
        o.id = OrderId(k);
        o.intent.plan = Some(PlanId(k));
        o.intent.symbol = SymbolId(sym);
        out.push(OutputBody::OrderUpdated(o));
        let mut f = samples::fill();
        f.id = FillId(k);
        f.order = OrderId(k);
        out.push(OutputBody::Filled(f));
        let mut l = samples::ledger_entry();
        l.seq = k;
        out.push(OutputBody::Ledger(l));
        let mut p = samples::position();
        p.symbol = SymbolId(sym);
        out.push(OutputBody::PositionUpdated(p));
        let mut i = samples::inference();
        i.symbol = SymbolId(sym);
        i.as_of = Ts(samples::ts().0 + k as i64);
        out.push(OutputBody::InferenceUpdated(i));
        let mut ab = samples::abstention();
        ab.symbol = SymbolId(sym);
        out.push(OutputBody::Abstained(ab));
        if k.is_multiple_of(5) {
            let mut t = samples::trade();
            t.id = TradeId(k / 5);
            t.plan = Some(PlanId(k));
            out.push(OutputBody::TradeClosed(t));
        }
    }
    out.truncate(n);
    out
}
