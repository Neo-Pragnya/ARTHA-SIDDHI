//! Backtests (docs/11 §4, docs/02 §6): one blocking kernel per seed on a pool of worker threads,
//! events to the store writer, then `artha_eval::aggregate` into a `BacktestReport`. Used by
//! `POST /backtests` (queued, with progress) and by `artha backtest` (directly).

use crate::envelope::wall_now_rfc3339;
use crate::error::{ApiError, ApiResult};
use crate::state::new_run_info;
use crate::store::StoreHandle;
use artha_core::config::MARKET_MODEL_VERSION;
use artha_core::eval::BacktestReport;
use artha_core::events::OutputEvent;
use artha_core::run::{RunConfig, RunStatus};
use artha_eval::{BacktestMeta, SeedRun, aggregate};
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// Events buffered per seed before a store batch is sent.
const BATCH: usize = 4096;

/// What one backtest runs.
#[derive(Debug, Clone)]
pub struct BacktestPlan {
    /// Report id (`bt_…`).
    pub report_id: String,
    /// Label.
    pub label: Option<String>,
    /// One configuration per seed (hashed; ids assigned).
    pub configs: Vec<RunConfig>,
    /// Store every event of each seed's run, not only trades, summaries and session-close
    /// portfolio rows (`artha backtest --keep-events`, docs/03 §10).
    pub keep_events: bool,
}

impl BacktestPlan {
    /// The configuration hash shared by every seed: the hash of the first configuration with its seed set to 0.
    pub fn config_hash(&self) -> ApiResult<String> {
        let Some(first) = self.configs.first() else {
            return Err(ApiError::unprocessable("a backtest needs at least one seed"));
        };
        let mut c = first.clone();
        c.seed = 0;
        Ok(c.compute_hash()?)
    }
}

/// A report id: `bt_` followed by 12 base32 digits of `n`.
pub fn report_id(n: u64) -> String {
    let id = artha_core::ids::RunId::from_u64(n);
    format!("bt_{}", &id.as_str()[4..])
}

/// Runs every seed of `plan` on `workers` threads, stores runs and the report, and writes
/// `<data_dir>/runs/<report_id>/report.json` when `data_dir` is given. Blocking.
pub fn run_report(
    store: &StoreHandle,
    plan: &BacktestPlan,
    workers: usize,
    done: &AtomicU32,
    data_dir: Option<&Path>,
) -> ApiResult<BacktestReport> {
    let config_hash = plan.config_hash()?;
    let other_trial_sharpes = other_trials(store, plan.label.as_deref(), &config_hash)?;
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<ApiResult<SeedRun>>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..workers.clamp(1, plan.configs.len().max(1)) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(cfg) = plan.configs.get(i) else { break };
                    let r = run_seed(store, cfg, plan.keep_events);
                    done.fetch_add(1, Ordering::Relaxed);
                    results.lock().push(r);
                }
            });
        }
    });
    let mut seeds = Vec::new();
    for r in results.into_inner() {
        seeds.push(r?);
    }
    let first_seed = plan.configs.first().map_or(0, |c| c.seed);
    let meta = BacktestMeta {
        report_id: plan.report_id.clone(),
        label: plan.label.clone(),
        config_hash,
        market_model_version: MARKET_MODEL_VERSION,
        status: "completed".into(),
        other_trial_sharpes,
        seed: first_seed,
        exercise: plan.configs.iter().any(RunConfig::is_exercise),
        null_market: plan.configs.iter().any(RunConfig::is_null_market),
    };
    let report = aggregate(seeds, &meta);
    let stored = report.clone();
    store.call_blocking(move |w| w.put_report(&stored, &wall_now_rfc3339()))??;
    if let Some(dir) = data_dir {
        write_report_file(dir, &report)?;
    }
    Ok(report)
}

/// Writes `<data_dir>/runs/<report_id>/report.json`; returns its path.
pub fn write_report_file(data_dir: &Path, report: &BacktestReport) -> ApiResult<PathBuf> {
    let dir = data_dir.join("runs").join(&report.report_id);
    std::fs::create_dir_all(&dir).map_err(|e| ApiError::internal(format!("report directory: {e}")))?;
    let path = dir.join("report.json");
    let text = serde_json::to_string_pretty(report).map_err(|e| ApiError::internal(e.to_string()))?;
    std::fs::write(&path, text).map_err(|e| ApiError::internal(format!("report file: {e}")))?;
    Ok(path)
}

/// Annualised pooled Sharpe of the other stored configurations with the same label.
fn other_trials(store: &StoreHandle, label: Option<&str>, hash: &str) -> ApiResult<Vec<f64>> {
    let label = label.map(str::to_owned);
    let hash = hash.to_owned();
    let reader = artha_store::Reader::open(store.path())?;
    let mut out = BTreeMap::new();
    let mut page = artha_store::Page::first(artha_store::MAX_LIMIT);
    loop {
        let p = reader.reports(&page)?;
        for r in &p.items {
            if r.label == label
                && r.config_hash != hash
                && let Some(s) = r.pooled.sharpe
            {
                out.insert(r.config_hash.clone(), s);
            }
        }
        match p.next_cursor {
            Some(c) => page = artha_store::Page::after(artha_store::MAX_LIMIT, c),
            None => break,
        }
    }
    Ok(out.into_values().collect())
}

/// One seed: run record, events in batches, final status.
fn run_seed(store: &StoreHandle, cfg: &RunConfig, keep_events: bool) -> ApiResult<SeedRun> {
    let info = new_run_info(cfg.clone(), RunStatus::Running);
    let id = cfg.id.clone();
    store.call_blocking(move |w| {
        w.create_run(&info)?;
        if keep_events {
            w.set_retention(&id, artha_store::Retention::Full);
        }
        Ok::<_, artha_store::StoreError>(())
    })??;
    run_stored(store, cfg)
}

/// Runs an already stored backtest run to the end: events in batches, then its final status. Blocking.
pub fn run_stored(store: &StoreHandle, cfg: &RunConfig) -> ApiResult<SeedRun> {
    let id = cfg.id.clone();
    let _run = tracing::info_span!("run", run = %id, seed = cfg.seed).entered();
    let mut buf: Vec<OutputEvent> = Vec::new();
    let outcome = artha_engine::run_backtest_with(cfg, |evs| {
        buf.extend_from_slice(evs);
        if buf.len() >= BATCH {
            store.apply_blocking(&id, std::mem::take(&mut buf));
        }
    });
    store.apply_blocking(&id, buf);
    let (status, result) = match outcome {
        Ok(o) => (o.status, Ok(o.into_seed_run())),
        Err(e) => (RunStatus::Failed, Err(ApiError::from(e))),
    };
    let rid = cfg.id.clone();
    store.call_blocking(move |w| w.set_run_status(&rid, status))??;
    result
}

/// State of a queued or running backtest.
#[derive(Debug, Clone)]
pub struct JobState {
    /// Label.
    pub label: Option<String>,
    /// Seeds.
    pub seeds: u32,
    /// Seeds done.
    pub done: Arc<AtomicU32>,
    /// "queued" | "running" | "completed" | "failed".
    pub status: String,
    /// Error of a failed backtest.
    pub error: Option<String>,
}

struct Job {
    plan: BacktestPlan,
    store: StoreHandle,
    data_dir: PathBuf,
}

/// Runs submitted backtests one after another, each on `workers` threads.
pub struct BacktestPool {
    tx: Mutex<std::sync::mpsc::Sender<Job>>,
    jobs: Arc<Mutex<BTreeMap<String, JobState>>>,
}

impl std::fmt::Debug for BacktestPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BacktestPool").finish_non_exhaustive()
    }
}

impl BacktestPool {
    /// Starts the coordinator thread.
    pub fn new(workers: usize) -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        let jobs: Arc<Mutex<BTreeMap<String, JobState>>> = Arc::new(Mutex::new(BTreeMap::new()));
        let j = Arc::clone(&jobs);
        let _ = std::thread::Builder::new()
            .name("artha-backtests".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    let id = job.plan.report_id.clone();
                    let done = {
                        let mut m = j.lock();
                        let Some(s) = m.get_mut(&id) else { continue };
                        s.status = "running".into();
                        Arc::clone(&s.done)
                    };
                    let r = run_report(&job.store, &job.plan, workers, &done, Some(&job.data_dir));
                    let mut m = j.lock();
                    if let Some(s) = m.get_mut(&id) {
                        match r {
                            Ok(_) => s.status = "completed".into(),
                            Err(e) => {
                                tracing::error!(report = %id, "backtest failed: {e}");
                                s.status = "failed".into();
                                s.error = Some(e.message);
                            }
                        }
                    }
                }
            });
        Self {
            tx: Mutex::new(tx),
            jobs,
        }
    }

    /// Queues a backtest.
    pub fn submit(&self, plan: BacktestPlan, store: StoreHandle, data_dir: PathBuf) -> ApiResult<()> {
        let state = JobState {
            label: plan.label.clone(),
            seeds: plan.configs.len() as u32,
            done: Arc::new(AtomicU32::new(0)),
            status: "queued".into(),
            error: None,
        };
        self.jobs.lock().insert(plan.report_id.clone(), state);
        self.tx
            .lock()
            .send(Job {
                plan,
                store,
                data_dir,
            })
            .map_err(|_| ApiError::internal("the backtest pool has stopped"))
    }

    /// Every job this process has seen, by report id.
    pub fn jobs(&self) -> BTreeMap<String, JobState> {
        self.jobs.lock().clone()
    }

    /// Backtests queued or running.
    pub fn running(&self) -> u64 {
        self.jobs
            .lock()
            .values()
            .filter(|j| j.status == "queued" || j.status == "running")
            .count() as u64
    }

    /// Forgets a finished job; `conflict` while it is queued or running.
    pub fn forget(&self, report_id: &str) -> ApiResult<()> {
        let mut m = self.jobs.lock();
        if let Some(j) = m.get(report_id)
            && (j.status == "queued" || j.status == "running")
        {
            return Err(ApiError::conflict("the backtest is still running"));
        }
        m.remove(report_id);
        Ok(())
    }
}
