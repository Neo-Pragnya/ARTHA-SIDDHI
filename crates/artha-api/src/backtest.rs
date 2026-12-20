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
use serde::{Deserialize, Serialize};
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
    let mut reports = run_sweep(store, std::slice::from_ref(plan), workers, &[done], data_dir)?;
    reports.pop().ok_or_else(|| ApiError::internal("no report"))
}

/// Runs several plans (the points of a sweep) and stores one report each. Every distinct
/// configuration of the sweep counts as a trial against every other point's deflated Sharpe, on
/// top of the earlier stored reports of the same label (docs/11 §4.4): each point's `trials` is
/// the number of distinct configurations in the sweep plus the earlier ones. A configuration whose
/// pooled Sharpe is undefined still counts in `trials` but adds nothing to the Sharpe variance. Blocking.
pub fn run_sweep(
    store: &StoreHandle,
    plans: &[BacktestPlan],
    workers: usize,
    done: &[&AtomicU32],
    data_dir: Option<&Path>,
) -> ApiResult<Vec<BacktestReport>> {
    let hashes = plans
        .iter()
        .map(BacktestPlan::config_hash)
        .collect::<ApiResult<Vec<String>>>()?;
    let earlier = plans
        .iter()
        .map(|p| other_trials(store, p.label.as_deref(), &hashes))
        .collect::<ApiResult<Vec<(Vec<f64>, u32)>>>()?;
    let mut seed_runs = Vec::with_capacity(plans.len());
    for (i, plan) in plans.iter().enumerate() {
        let zero = AtomicU32::new(0);
        seed_runs.push(run_seeds(
            store,
            plan,
            workers,
            done.get(i).copied().unwrap_or(&zero),
        )?);
    }
    let meta = |i: usize, others: Vec<f64>, extra: u32| BacktestMeta {
        report_id: plans[i].report_id.clone(),
        label: plans[i].label.clone(),
        config_hash: hashes[i].clone(),
        market_model_version: MARKET_MODEL_VERSION,
        status: "completed".into(),
        other_trial_sharpes: others,
        extra_trials: extra,
        seed: plans[i].configs.first().map_or(0, |c| c.seed),
        exercise: plans[i].configs.iter().any(RunConfig::is_exercise),
        null_market: plans[i].configs.iter().any(RunConfig::is_null_market),
    };
    // First pass (only with several points): each point's own pooled Sharpe.
    let own: Vec<Option<f64>> = if plans.len() > 1 {
        (0..plans.len())
            .map(|i| {
                aggregate(seed_runs[i].clone(), &meta(i, earlier[i].0.clone(), earlier[i].1))
                    .pooled
                    .sharpe
            })
            .collect()
    } else {
        vec![None]
    };
    let mut reports = Vec::with_capacity(plans.len());
    for (i, runs) in seed_runs.into_iter().enumerate() {
        // The other distinct configurations of this sweep under the same label.
        let mut others = earlier[i].0.clone();
        let mut extra = earlier[i].1;
        let mut seen: Vec<&str> = vec![hashes[i].as_str()];
        for j in 0..plans.len() {
            if plans[j].label != plans[i].label || seen.contains(&hashes[j].as_str()) {
                continue;
            }
            seen.push(hashes[j].as_str());
            match own[j] {
                Some(s) => others.push(s),
                None => extra += 1,
            }
        }
        let report = aggregate(runs, &meta(i, others, extra));
        let stored = report.clone();
        store.call_blocking(move |w| w.put_report(&stored, &wall_now_rfc3339()))??;
        if let Some(dir) = data_dir {
            write_report_file(dir, &report)?;
        }
        reports.push(report);
    }
    Ok(reports)
}

/// Runs every seed of `plan` on `workers` threads and stores the runs.
fn run_seeds(
    store: &StoreHandle,
    plan: &BacktestPlan,
    workers: usize,
    done: &AtomicU32,
) -> ApiResult<Vec<SeedRun>> {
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
    results.into_inner().into_iter().collect()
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

/// The stored configurations with the same label whose hash is not one of `exclude` (the
/// configurations being run now): the annualised pooled Sharpe of each that has one, and the count
/// of those that have none (they still count as trials).
fn other_trials(store: &StoreHandle, label: Option<&str>, exclude: &[String]) -> ApiResult<(Vec<f64>, u32)> {
    let label = label.map(str::to_owned);
    let reader = artha_store::Reader::open(store.path())?;
    let mut out: BTreeMap<String, Option<f64>> = BTreeMap::new();
    let mut page = artha_store::Page::first(artha_store::MAX_LIMIT);
    loop {
        let p = reader.reports(&page)?;
        for r in &p.items {
            if r.label == label && !exclude.contains(&r.config_hash) {
                let slot = out.entry(r.config_hash.clone()).or_insert(None);
                if slot.is_none() {
                    *slot = r.pooled.sharpe;
                }
            }
        }
        match p.next_cursor {
            Some(c) => page = artha_store::Page::after(artha_store::MAX_LIMIT, c),
            None => break,
        }
    }
    let sharpes: Vec<f64> = out.values().filter_map(|s| *s).collect();
    let without = out.values().filter(|s| s.is_none()).count();
    Ok((sharpes, u32::try_from(without).unwrap_or(u32::MAX)))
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
    plans: Vec<BacktestPlan>,
    sweep: Option<SweepHead>,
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
                    let ids: Vec<String> = job.plans.iter().map(|p| p.report_id.clone()).collect();
                    let dones: Vec<Arc<AtomicU32>> = {
                        let mut m = j.lock();
                        ids.iter()
                            .map(|id| match m.get_mut(id) {
                                Some(s) => {
                                    s.status = "running".into();
                                    Arc::clone(&s.done)
                                }
                                None => Arc::new(AtomicU32::new(0)),
                            })
                            .collect()
                    };
                    let refs: Vec<&AtomicU32> = dones.iter().map(AsRef::as_ref).collect();
                    let r = run_sweep(&job.store, &job.plans, workers, &refs, Some(&job.data_dir)).and_then(
                        |reports| {
                            if let Some(head) = &job.sweep {
                                write_sweep_file(&job.data_dir, &head.summary(&reports))?;
                            }
                            Ok(())
                        },
                    );
                    let mut m = j.lock();
                    for id in &ids {
                        if let Some(s) = m.get_mut(id) {
                            match &r {
                                Ok(()) => s.status = "completed".into(),
                                Err(e) => {
                                    tracing::error!(report = %id, "backtest failed: {e}");
                                    s.status = "failed".into();
                                    s.error = Some(e.message.clone());
                                }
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
        self.submit_sweep(vec![plan], None, store, data_dir)
    }

    /// Queues the points of a sweep (or one plan with `sweep = None`) as one job: they run one
    /// after another and their reports count each other as trials.
    pub fn submit_sweep(
        &self,
        plans: Vec<BacktestPlan>,
        sweep: Option<SweepHead>,
        store: StoreHandle,
        data_dir: PathBuf,
    ) -> ApiResult<()> {
        {
            let mut m = self.jobs.lock();
            for plan in &plans {
                m.insert(
                    plan.report_id.clone(),
                    JobState {
                        label: plan.label.clone(),
                        seeds: plan.configs.len() as u32,
                        done: Arc::new(AtomicU32::new(0)),
                        status: "queued".into(),
                        error: None,
                    },
                );
            }
        }
        self.tx
            .lock()
            .send(Job {
                plans,
                sweep,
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

/// A sweep id: `sw_` followed by 12 base32 digits of `n`.
pub fn sweep_id(n: u64) -> String {
    let id = artha_core::ids::RunId::from_u64(n);
    format!("sw_{}", &id.as_str()[4..])
}

/// One `key = value` of a sweep point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SetEntry {
    /// Dotted key.
    pub key: String,
    /// Value.
    #[schema(value_type = Object)]
    pub value: serde_json::Value,
}

/// One grid point of a sweep and its headline results.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SweepPoint {
    /// Report of this point.
    pub report_id: String,
    /// The swept keys' values at this point.
    pub set: Vec<SetEntry>,
    /// Configuration hash.
    pub config_hash: String,
    /// Trades, all seeds.
    pub trades: u32,
    /// Median net return across seeds.
    pub net_median: f64,
    /// Pooled expectancy in R (`None` below 30 trades).
    pub expectancy_r: Option<f64>,
    /// Pooled annualised Sharpe.
    pub sharpe: Option<f64>,
    /// Trials counted against this point (the grid's distinct configurations plus earlier ones).
    pub trials: u32,
    /// Deflated Sharpe ratio.
    pub dsr: Option<f64>,
}

/// The sweep report: one stored backtest report per grid point (`<data_dir>/runs/<sweep_id>/sweep.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SweepSummary {
    /// Sweep id (`sw_…`).
    pub sweep_id: String,
    /// Label shared by every point.
    pub label: Option<String>,
    /// Swept keys, slowest-varying first.
    pub keys: Vec<String>,
    /// Points in grid order.
    pub points: Vec<SweepPoint>,
    /// The fixed synthetic-data sentence.
    pub notice: String,
}

/// What a queued sweep needs to write its summary.
#[derive(Debug, Clone)]
pub struct SweepHead {
    /// Sweep id.
    pub sweep_id: String,
    /// Label.
    pub label: Option<String>,
    /// Swept keys.
    pub keys: Vec<String>,
    /// Each point's swept values, in plan order.
    pub points: Vec<Vec<crate::methods::Set>>,
}

impl SweepHead {
    /// The summary of the finished points (`reports` in plan order).
    pub fn summary(&self, reports: &[BacktestReport]) -> SweepSummary {
        SweepSummary {
            sweep_id: self.sweep_id.clone(),
            label: self.label.clone(),
            keys: self.keys.clone(),
            points: reports
                .iter()
                .zip(&self.points)
                .map(|(r, set)| SweepPoint {
                    report_id: r.report_id.clone(),
                    set: set
                        .iter()
                        .map(|(k, v)| SetEntry {
                            key: k.clone(),
                            value: v.clone(),
                        })
                        .collect(),
                    config_hash: r.config_hash.clone(),
                    trades: r.pooled.overall.trades,
                    net_median: r.net_return.median,
                    expectancy_r: r.pooled.overall.expectancy_r,
                    sharpe: r.pooled.sharpe,
                    trials: r.trials,
                    dsr: r.dsr,
                })
                .collect(),
            notice: reports.first().map_or_else(
                || artha_core::eval::SYNTHETIC_NOTICE.to_owned(),
                |r| r.notice.clone(),
            ),
        }
    }
}

fn sweep_path(data_dir: &Path, sweep_id: &str) -> ApiResult<PathBuf> {
    if !sweep_id.starts_with("sw_") || sweep_id.contains(['/', '\\', '.']) {
        return Err(ApiError::not_found(format!("sweep {sweep_id} not found")));
    }
    Ok(data_dir.join("runs").join(sweep_id).join("sweep.json"))
}

/// Writes `<data_dir>/runs/<sweep_id>/sweep.json`; returns its path.
pub fn write_sweep_file(data_dir: &Path, sweep: &SweepSummary) -> ApiResult<PathBuf> {
    let path = sweep_path(data_dir, &sweep.sweep_id)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| ApiError::internal(format!("sweep directory: {e}")))?;
    }
    let text = serde_json::to_string_pretty(sweep).map_err(|e| ApiError::internal(e.to_string()))?;
    std::fs::write(&path, text).map_err(|e| ApiError::internal(format!("sweep file: {e}")))?;
    Ok(path)
}

/// Reads a sweep summary; `None` when it has not been written (yet).
pub fn read_sweep_file(data_dir: &Path, sweep_id: &str) -> ApiResult<Option<SweepSummary>> {
    let path = sweep_path(data_dir, sweep_id)?;
    match std::fs::read_to_string(&path) {
        Ok(t) => Ok(Some(
            serde_json::from_str(&t).map_err(|e| ApiError::internal(e.to_string()))?,
        )),
        Err(_) => Ok(None),
    }
}

/// The stored run configurations of a report's seeds, in seed order.
pub fn report_configs(reader: &artha_store::Reader, report: &BacktestReport) -> ApiResult<Vec<RunConfig>> {
    let mut out = Vec::with_capacity(report.seeds.len());
    for s in &report.seeds {
        let info = reader.run(&s.run_id)?.ok_or_else(|| {
            ApiError::not_found(format!(
                "run {} of report {} is not stored",
                s.run_id, report.report_id
            ))
        })?;
        out.push(info.config);
    }
    Ok(out)
}

/// Compares two stored reports seed by seed (`paired`), refusing reports whose seeds, sessions,
/// first day, burn-in or market settings differ; or as two independent samples.
pub fn compare_reports(
    reader: &artha_store::Reader,
    a: &str,
    b: &str,
    paired: bool,
) -> ApiResult<artha_core::eval::Comparison> {
    let load = |id: &str| {
        reader
            .report(id)?
            .ok_or_else(|| ApiError::not_found(format!("report {id} not found")))
    };
    let (ra, rb) = (load(a)?, load(b)?);
    if paired {
        let (ca, cb) = (report_configs(reader, &ra)?, report_configs(reader, &rb)?);
        if let Some(why) = crate::methods::pairing_problem(&ca, &cb) {
            return Err(ApiError::unprocessable(format!(
                "reports {a} and {b} cannot be paired: {why}; compare them with --unpaired"
            )));
        }
    }
    Ok(artha_eval::compare(a, &ra.seeds, b, &rb.seeds, paired))
}

/// One seed's reproduction check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct Reproduced {
    /// Seed.
    pub seed: u64,
    /// Stored config hash of the seed's run.
    pub config_hash: String,
    /// Config hash recomputed from the stored configuration.
    pub config_hash_now: String,
    /// Stored output hash.
    pub output_hash: String,
    /// Output hash of the rerun.
    pub output_hash_now: String,
    /// Both hashes equal.
    pub same: bool,
}

/// Reruns every seed of a stored report from its stored configuration (in memory, nothing stored)
/// and compares the config hash and the output hash with the stored ones. Blocking.
pub fn reproduce(
    reader: &artha_store::Reader,
    report_id: &str,
    workers: usize,
) -> ApiResult<Vec<Reproduced>> {
    let report = reader
        .report(report_id)?
        .ok_or_else(|| ApiError::not_found(format!("report {report_id} not found")))?;
    let configs = report_configs(reader, &report)?;
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<ApiResult<Reproduced>>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..workers.clamp(1, configs.len().max(1)) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let (Some(cfg), Some(seed)) = (configs.get(i), report.seeds.get(i)) else {
                        break;
                    };
                    let r = (|| {
                        let now = cfg.compute_hash()?;
                        let o = artha_engine::run_backtest_with(cfg, |_| {})?;
                        let out_now = o.into_seed_run().result.output_hash;
                        Ok(Reproduced {
                            seed: cfg.seed,
                            config_hash: cfg.config_hash.clone(),
                            same: now == cfg.config_hash && out_now == seed.output_hash,
                            config_hash_now: now,
                            output_hash: seed.output_hash.clone(),
                            output_hash_now: out_now,
                        })
                    })();
                    out.lock().push(r);
                }
            });
        }
    });
    let mut v = out.into_inner().into_iter().collect::<ApiResult<Vec<_>>>()?;
    v.sort_by_key(|r| r.seed);
    Ok(v)
}
