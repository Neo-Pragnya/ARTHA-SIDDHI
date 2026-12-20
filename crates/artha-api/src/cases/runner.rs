//! Running a case: its configuration over the defaults, the kernel with its scheduled commands,
//! the expectations, and the stored output hash (docs/plan/wp-46-case-library.md §1, §3).

use super::file::{CaseEntry, CaseFile, Level, RunSpec};
use super::matcher::{self, ExpectResult};
use super::rows::{Row, RunRecord};
use super::unit;
use crate::error::{ApiError, ApiResult};
use crate::state::{RunDefaults, RunOverrides, merge};
use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::events::{InputEvent, OutputEvent};
use artha_core::ids::{RunId, SymbolId};
use artha_core::market::Bar;
use artha_core::run::{RunConfig, RunMode, RunStatus};
use artha_core::time::{MINUTE_MS, Timeframe, TradingDay};
use artha_engine::PaperSession;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

/// The result of one case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CaseResult {
    /// Case id.
    pub id: String,
    /// True when every expectation held and the output hashes equal the stored ones.
    pub passed: bool,
    /// Every expectation with its observed value.
    pub expectations: Vec<ExpectResult>,
    /// Output hash per run (`main`, `control`; `unit` for a unit case).
    pub hashes: BTreeMap<String, String>,
    /// The stored hashes (`<id>.hash`); empty when the file is missing.
    pub stored_hashes: BTreeMap<String, String>,
    /// True when `hashes` equals `stored_hashes`.
    pub hash_ok: bool,
    /// Wall time of the case, milliseconds.
    pub elapsed_ms: u64,
    /// Why the case could not run, if it could not.
    pub error: Option<String>,
    /// The worked numbers of a unit case.
    pub worked: Option<Value>,
}

impl CaseResult {
    /// Expectations that held.
    pub fn passed_count(&self) -> usize {
        self.expectations.iter().filter(|e| e.passed).count()
    }
}

/// The defaults a case starts from: the configuration directory's sections with no server preset.
pub fn case_defaults(d: &RunDefaults) -> RunDefaults {
    RunDefaults {
        preset: None,
        market_preset: None,
        ..d.clone()
    }
}

/// The reported trading days of a configuration.
pub fn reported_days(cfg: &RunConfig) -> Vec<TradingDay> {
    let cal = UsEquityCalendar;
    let mut d = if cal.is_trading_day(cfg.start_day) {
        cfg.start_day
    } else {
        cal.next_trading_day(cfg.start_day)
    };
    let mut out = Vec::with_capacity(cfg.sessions as usize);
    for i in 0..cfg.sessions {
        if i > 0 {
            d = cal.next_trading_day(d);
        }
        out.push(d);
    }
    out
}

/// The run configuration of a `[run]` block over `defaults` (exactly as `POST /runs` builds it).
pub fn build_config(
    defaults: &RunDefaults,
    spec: &RunSpec,
    mode: RunMode,
    id: RunId,
    label: Option<String>,
) -> ApiResult<RunConfig> {
    let o = RunOverrides {
        market: spec.market.clone(),
        policy: spec.policy.clone(),
        strategies: spec.strategies.clone(),
        siddhi: spec.siddhi.clone(),
        screener: spec.screener.clone(),
        burn_in_sessions: Some(spec.burn_in_sessions),
        preset: spec.preset,
        market_preset: spec.market_preset,
        sets: {
            let mut sets = match &spec.enable_only {
                Some(ids) => crate::methods::only_strategies(defaults, ids)?,
                None => Vec::new(),
            };
            sets.extend(spec.set.iter().map(|(k, v)| (k.clone(), v.clone())));
            sets
        },
    };
    case_defaults(defaults).config(
        id,
        mode,
        spec.seed,
        spec.sessions,
        spec.start_day,
        spec.starting_cash,
        label,
        &o,
    )
}

/// `[run]` with the `[control]` table merged over it.
pub fn control_spec(spec: &RunSpec, control: &Value) -> ApiResult<RunSpec> {
    merge(spec, Some(control), "control")
}

/// The scheduled commands of a spec as input events of `cfg`'s reported sessions.
pub fn scheduled_events(cfg: &RunConfig, spec: &RunSpec) -> ApiResult<Vec<InputEvent>> {
    let days = reported_days(cfg);
    spec.commands
        .iter()
        .map(|c| {
            let day = days.get(c.day_offset as usize).ok_or_else(|| {
                ApiError::unprocessable(format!(
                    "command day_offset {} is after the last session",
                    c.day_offset
                ))
            })?;
            let open = UsEquityCalendar.session_bounds(*day).open;
            Ok(InputEvent::Command {
                ts: open.plus_ms(i64::from(c.minute) * MINUTE_MS),
                cmd: c.command.clone(),
            })
        })
        .collect()
}

/// Runs a spec to the end and keeps every output event.
pub fn run_spec(defaults: &RunDefaults, spec: &RunSpec, id: RunId) -> ApiResult<RunRecord> {
    let cfg = build_config(defaults, spec, RunMode::Backtest, id, None)?;
    run_config(&cfg, spec, |_| {})
}

/// Runs `cfg` with the spec's scheduled commands; `sink` sees every step's events as they come.
pub fn run_config(
    cfg: &RunConfig,
    spec: &RunSpec,
    mut sink: impl FnMut(&[OutputEvent]),
) -> ApiResult<RunRecord> {
    let mut session = PaperSession::new(cfg)?;
    session.schedule(scheduled_events(cfg, spec)?);
    let mut events = Vec::new();
    let mut buf = Vec::new();
    let watched = watched_symbols(spec);
    let mut bars: Vec<(u32, Bar)> = Vec::new();
    while session.advance(artha_engine::StepUnit::Session, &mut buf) {
        sink(&buf);
        events.append(&mut buf);
        let v = session.view();
        for s in &watched {
            let last = bars.iter().rev().find(|(x, _)| x == s).map(|(_, b)| b.ts);
            for b in v.bars(SymbolId(*s), Timeframe::M1) {
                if last.is_none_or(|t| b.ts > t) {
                    bars.push((*s, *b));
                }
            }
        }
    }
    let v = session.view();
    let status = match v.status() {
        RunStatus::Running | RunStatus::Created => RunStatus::Completed,
        s => s,
    };
    let invariant_failures = v.invariant_failures().to_vec();
    let summary = v.summary().cloned();
    let record = v.inference_record().clone();
    let output_hash = session.output_hash();
    let truth = session.take_truth();
    let truth_report = serde_json::to_value(artha_eval::truth_report(&truth, &record)).ok();
    Ok(RunRecord {
        days: reported_days(cfg),
        config: cfg.clone(),
        events,
        truth,
        output_hash,
        status,
        invariant_failures,
        summary,
        bars,
        truth_report,
    })
}

/// The symbols a case names in its scripts and commands: their minute bars become `bar` rows.
fn watched_symbols(spec: &RunSpec) -> Vec<u32> {
    let mut out = std::collections::BTreeSet::new();
    if let Some(scripts) = spec
        .market
        .as_ref()
        .and_then(|m| m.get("scripts"))
        .and_then(Value::as_array)
    {
        for s in scripts {
            if let Some(n) = s.get("symbol").and_then(Value::as_u64) {
                out.insert(n as u32);
            }
        }
    }
    for c in &spec.commands {
        if let Ok(v) = serde_json::to_value(&c.command)
            && let Some(n) = v.get("symbol").and_then(Value::as_u64)
        {
            out.insert(n as u32);
        }
    }
    out.into_iter().collect()
}

/// Reads `<id>.hash` (`main <hex>` lines); empty when absent.
pub fn read_hashes(path: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(path).map_or_else(
        |_| BTreeMap::new(),
        |t| {
            t.lines()
                .filter_map(|l| l.split_once(' '))
                .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
                .collect()
        },
    )
}

/// Writes `<id>.hash`.
pub fn write_hashes(path: &Path, hashes: &BTreeMap<String, String>) -> ApiResult<()> {
    let text = hashes.iter().fold(String::new(), |mut s, (k, v)| {
        s.push_str(k);
        s.push(' ');
        s.push_str(v);
        s.push('\n');
        s
    });
    std::fs::write(path, text).map_err(|e| ApiError::internal(format!("writing {}: {e}", path.display())))
}

/// The id a case run gets (not stored unless kept).
fn case_run_id(case: &CaseFile, which: &str) -> RunId {
    let mut h = Sha256::new();
    h.update(case.id.as_bytes());
    h.update(which.as_bytes());
    let d = h.finalize();
    let mut b = [0u8; 8];
    b.copy_from_slice(&d[..8]);
    RunId::from_u64(u64::from_le_bytes(b) >> 1)
}

/// Runs the runs of a case (main, and control when present) and returns them by name.
pub fn run_records(defaults: &RunDefaults, case: &CaseFile) -> ApiResult<BTreeMap<String, RunRecord>> {
    let spec = case
        .run
        .as_ref()
        .ok_or_else(|| ApiError::unprocessable(format!("case {} has no [run]", case.id)))?;
    let mut out = BTreeMap::new();
    out.insert(
        "main".to_owned(),
        run_spec(defaults, spec, case_run_id(case, "main"))?,
    );
    if let Some(c) = &case.control {
        let cs = control_spec(spec, c)?;
        out.insert(
            "control".to_owned(),
            run_spec(defaults, &cs, case_run_id(case, "control"))?,
        );
    }
    Ok(out)
}

/// Evaluates a case's expectations on its runs.
pub fn evaluate(case: &CaseFile, runs: &BTreeMap<String, RunRecord>) -> Vec<ExpectResult> {
    case.expect
        .iter()
        .map(|e| {
            let which = e.run.as_deref().unwrap_or("main");
            match runs.get(which) {
                Some(r) => matcher::evaluate(e, r),
                None => missing(e, which),
            }
        })
        .collect()
}

fn missing(e: &super::file::Expect, which: &str) -> ExpectResult {
    ExpectResult {
        kind: e.kind.clone(),
        run: which.to_owned(),
        note: e.note.clone(),
        passed: false,
        matched: 0,
        count: e.count.clone().unwrap_or_else(|| json!({"min": 1})),
        expected: e.fields.clone(),
        observed: json!(format!("no {which} run")),
    }
}

/// Every invariant implied for a run case: completed or halted as its own expectations say, and
/// no invariant failure.
fn implied(runs: &BTreeMap<String, RunRecord>) -> Vec<ExpectResult> {
    runs.iter()
        .filter(|(_, r)| !r.invariant_failures.is_empty())
        .map(|(k, r)| ExpectResult {
            kind: "invariant".into(),
            run: k.clone(),
            note: "no invariant of docs/13 §2 is violated (implied for every case)".into(),
            passed: false,
            matched: 0,
            count: json!(0),
            expected: BTreeMap::new(),
            observed: json!(r.invariant_failures),
        })
        .collect()
}

/// Evaluates a unit case: its registered function's rows against its expectations.
pub fn evaluate_unit(case: &CaseFile, rows: &[Row]) -> Vec<ExpectResult> {
    case.expect
        .iter()
        .map(|e| {
            let count = e.count.clone().unwrap_or_else(|| json!({"min": 1}));
            let sel = matcher::selectors_of(&e.fields);
            matcher::evaluate_rows(
                rows,
                &e.fields,
                &sel,
                &count,
                "unit",
                |passed, matched, observed| ExpectResult {
                    kind: e.kind.clone(),
                    run: "unit".into(),
                    note: e.note.clone(),
                    passed,
                    matched,
                    count: count.clone(),
                    expected: e.fields.clone(),
                    observed,
                },
            )
        })
        .collect()
}

/// Runs one case and checks it against its stored hashes.
pub fn run_case(defaults: &RunDefaults, entry: &CaseEntry) -> CaseResult {
    let t0 = std::time::Instant::now();
    let stored = read_hashes(&entry.hash_path());
    let (expectations, hashes, worked, error) = match execute(defaults, &entry.case) {
        Ok(x) => (x.expectations, x.hashes, x.worked, None),
        Err(e) => (Vec::new(), BTreeMap::new(), None, Some(e.message)),
    };
    let hash_ok = !hashes.is_empty() && hashes == stored;
    let passed = error.is_none() && hash_ok && expectations.iter().all(|e| e.passed);
    CaseResult {
        id: entry.case.id.clone(),
        passed,
        expectations,
        hashes,
        stored_hashes: stored,
        hash_ok,
        elapsed_ms: u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX),
        error,
        worked,
    }
}

/// What executing a case produced.
#[derive(Debug, Clone)]
pub struct Executed {
    /// Expectation results (implied invariants included).
    pub expectations: Vec<ExpectResult>,
    /// Output hash per run.
    pub hashes: BTreeMap<String, String>,
    /// Unit worked numbers.
    pub worked: Option<Value>,
    /// The runs (run cases).
    pub runs: BTreeMap<String, RunRecord>,
}

/// Executes a case (runs or unit function) and evaluates it, without the hash check.
pub fn execute(defaults: &RunDefaults, case: &CaseFile) -> ApiResult<Executed> {
    match case.level {
        Level::Run => {
            let runs = run_records(defaults, case)?;
            let mut expectations = evaluate(case, &runs);
            expectations.extend(implied(&runs));
            let hashes = runs
                .iter()
                .map(|(k, r)| (k.clone(), r.output_hash.clone()))
                .collect();
            Ok(Executed {
                expectations,
                hashes,
                worked: None,
                runs,
            })
        }
        Level::Unit => {
            let name = case.unit.as_deref().unwrap_or("");
            let f = unit::lookup(name)
                .ok_or_else(|| ApiError::unprocessable(format!("unknown unit function {name}")))?;
            let rows = f();
            let worked = Value::Array(rows.iter().cloned().map(Value::Object).collect());
            let text = serde_json::to_string(&worked).map_err(|e| ApiError::internal(e.to_string()))?;
            let mut hashes = BTreeMap::new();
            hashes.insert("unit".to_owned(), hex(Sha256::digest(text.as_bytes()).as_slice()));
            Ok(Executed {
                expectations: evaluate_unit(case, &rows),
                hashes,
                worked: Some(worked),
                runs: BTreeMap::new(),
            })
        }
    }
}

fn hex(b: &[u8]) -> String {
    use std::fmt::Write as _;
    b.iter().fold(String::with_capacity(b.len() * 2), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

/// Runs many cases on `workers` threads; results in input order.
pub fn run_all(defaults: &RunDefaults, entries: &[CaseEntry], workers: usize) -> Vec<CaseResult> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let slots: Vec<parking_lot::Mutex<Option<CaseResult>>> =
        entries.iter().map(|_| parking_lot::Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..workers.clamp(1, entries.len().max(1)) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(e) = entries.get(i) else { break };
                    *slots[i].lock() = Some(run_case(defaults, e));
                }
            });
        }
    });
    slots
        .into_iter()
        .filter_map(parking_lot::Mutex::into_inner)
        .collect()
}

/// Runs one run of a case as a stored paper run (labelled `case: <id>`, every event kept, truth
/// stored) so the console can open it; returns its id and record. Used by `artha case run --keep`
/// and `POST /cases/{id}/run`.
pub fn run_stored(
    store: &crate::store::StoreHandle,
    defaults: &RunDefaults,
    case: &CaseFile,
    which: &str,
    id: &RunId,
) -> ApiResult<RunRecord> {
    let base = case
        .run
        .as_ref()
        .ok_or_else(|| ApiError::unprocessable(format!("case {} has no [run]", case.id)))?;
    let spec = match (which, &case.control) {
        ("control", Some(c)) => control_spec(base, c)?,
        ("control", None) => {
            return Err(ApiError::unprocessable(format!(
                "case {} has no [control]",
                case.id
            )));
        }
        _ => base.clone(),
    };
    let label = format!(
        "case: {}{}",
        case.id,
        if which == "control" { " (control)" } else { "" }
    );
    let cfg = build_config(defaults, &spec, RunMode::Paper, id.clone(), Some(label))?;
    let info = crate::state::new_run_info(cfg.clone(), RunStatus::Running);
    let rid = id.clone();
    store.call_blocking(move |w| {
        w.create_run(&info)?;
        w.set_retention(&rid, artha_store::Retention::Full);
        Ok::<_, artha_store::StoreError>(())
    })??;
    let rec = run_config(&cfg, &spec, |evs| store.apply_blocking(id, evs.to_vec()))?;
    let truth = rec.truth.clone();
    let status = rec.status;
    let rid = id.clone();
    store.call_blocking(move |w| {
        for t in &truth {
            w.put_truth(&rid, t)?;
        }
        w.set_run_status(&rid, status)
    })??;
    store.flush_blocking()?;
    Ok(rec)
}
