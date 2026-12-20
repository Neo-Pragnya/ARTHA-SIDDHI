//! The run driver (docs/02 §5–6): one thread per active paper run owns the [`PaperSession`], paces it
//! by the virtual clock (pause, step, speeds, unpaced), applies queued commands at step boundaries,
//! publishes snapshots, and hands output events to the store writer and the broadcast hub.

mod pacing;
pub mod snapshot;

use crate::dto::{ClockCommand, ClockStep};
use crate::error::{ApiError, ApiResult};
use crate::hub::HubSender;
use crate::store::StoreHandle;
use arc_swap::ArcSwap;
use artha_core::events::Command;
use artha_core::market::Universe;
use artha_core::run::{RunConfig, RunStatus};
use artha_core::time::TradingDay;
use artha_core::truth::TruthSession;
use artha_engine::{PaperSession, StepUnit};
use parking_lot::{Mutex, RwLock};
use snapshot::{BarCache, Snapshot, SnapshotExtras};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

pub(crate) mod run;

/// A message to the run driver.
#[derive(Debug)]
pub enum DriverMsg {
    /// Clock control.
    Clock(ClockCommand),
    /// A command, queued for the next step boundary.
    Command(Command),
    /// Reveal the hidden labels of `day` (the paper run is then marked `truth_revealed`).
    Reveal(TradingDay, oneshot::Sender<Option<TruthSession>>),
}

/// Step timings and counters of the driver, for `/metrics`.
#[derive(Debug, Default)]
pub struct DriverStats {
    /// Steps taken.
    pub steps: AtomicU64,
    /// Output events emitted.
    pub events: AtomicU64,
    durations_us: Mutex<VecDeque<u32>>,
    rate: Mutex<(Option<Instant>, u64, f64)>,
}

impl DriverStats {
    fn record(&self, d: Duration, events: usize) {
        self.steps.fetch_add(1, Ordering::Relaxed);
        let total = self.events.fetch_add(events as u64, Ordering::Relaxed) + events as u64;
        let mut q = self.durations_us.lock();
        if q.len() == 4096 {
            q.pop_front();
        }
        q.push_back(u32::try_from(d.as_micros()).unwrap_or(u32::MAX));
        drop(q);
        let mut r = self.rate.lock();
        let now = Instant::now();
        match r.0 {
            Some(t) if now.duration_since(t) >= Duration::from_secs(1) => {
                let secs = now.duration_since(t).as_secs_f64();
                r.2 = (total - r.1) as f64 / secs;
                *r = (Some(now), total, r.2);
            }
            Some(_) => {}
            None => *r = (Some(now), total, 0.0),
        }
    }

    /// `(p50, p99)` of recent step durations, milliseconds.
    pub fn percentiles_ms(&self) -> (f64, f64) {
        let mut v: Vec<u32> = self.durations_us.lock().iter().copied().collect();
        if v.is_empty() {
            return (0.0, 0.0);
        }
        v.sort_unstable();
        let at = |q: f64| f64::from(v[((v.len() - 1) as f64 * q).round() as usize]) / 1000.0;
        (at(0.5), at(0.99))
    }

    /// Output events per wall second over the last window.
    pub fn events_per_sec(&self) -> f64 {
        self.rate.lock().2
    }
}

/// The active paper run as handlers see it: published snapshots, the bar cache and the driver's inbox.
#[derive(Debug)]
pub struct ActiveRun {
    /// Run configuration.
    pub config: Arc<RunConfig>,
    /// Universe.
    pub universe: Arc<Universe>,
    snapshot: ArcSwap<Snapshot>,
    bars: RwLock<BarCache>,
    ctl: Mutex<mpsc::Sender<DriverMsg>>,
    finished: AtomicBool,
    client_refs: AtomicU64,
    /// Driver timings.
    pub stats: DriverStats,
}

impl ActiveRun {
    /// The latest published snapshot.
    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.snapshot.load_full()
    }

    /// Reads the bar cache.
    pub fn with_bars<R>(&self, f: impl FnOnce(&BarCache) -> R) -> R {
        f(&self.bars.read())
    }

    /// A new manual-order reference, `mo-<n>` with `n` counting from 1 within the run.
    pub fn next_client_ref(&self) -> String {
        format!("mo-{}", self.client_refs.fetch_add(1, Ordering::Relaxed) + 1)
    }

    /// True while the run can still step (created, running or paused).
    pub fn is_live(&self) -> bool {
        !self.finished.load(Ordering::Acquire)
    }

    /// Sends a message to the driver; `conflict` when the run has finished.
    pub fn send(&self, msg: DriverMsg) -> ApiResult<()> {
        if !self.is_live() {
            return Err(ApiError::conflict("the run has finished"));
        }
        self.ctl
            .lock()
            .send(msg)
            .map_err(|_| ApiError::conflict("the run has finished"))
    }
}

/// Builds the paper session (blocking: warms the models up) and starts its driver thread.
pub fn start(config: RunConfig, store: StoreHandle, hub: HubSender) -> Result<Arc<ActiveRun>, ApiError> {
    start_with(config, store, hub, Vec::new())
}

/// [`start`] with input events scheduled into the sessions as they load (a case's commands at
/// fixed times; `POST /cases/{id}/run` with `paused`).
pub fn start_with(
    config: RunConfig,
    store: StoreHandle,
    hub: HubSender,
    scheduled: Vec<artha_core::events::InputEvent>,
) -> Result<Arc<ActiveRun>, ApiError> {
    let mut session = PaperSession::new(&config)?;
    if !scheduled.is_empty() {
        session.schedule(scheduled);
    }
    let config = Arc::new(config);
    let universe = Arc::new(session.view().universe().clone());
    let extras = SnapshotExtras {
        strategies_enabled: config
            .strategies
            .strategies
            .iter()
            .map(|s| (s.id.clone(), s.enabled))
            .collect(),
        evaluation: Arc::new(run::evaluation(session.view())),
        truth_report: None,
        truth_revealed: false,
    };
    let snap = Snapshot::build(
        &session.view(),
        &config,
        &universe,
        0,
        60,
        true,
        RunStatus::Created,
        &extras,
    );
    let mut cache = BarCache::default();
    cache.update(&session.view(), universe.len());
    let (tx, rx) = mpsc::channel();
    let active = Arc::new(ActiveRun {
        config: Arc::clone(&config),
        universe,
        snapshot: ArcSwap::from_pointee(snap),
        bars: RwLock::new(cache),
        ctl: Mutex::new(tx),
        finished: AtomicBool::new(false),
        client_refs: AtomicU64::new(0),
        stats: DriverStats::default(),
    });
    let driver = run::Driver::new(session, Arc::clone(&active), rx, store, hub, extras);
    std::thread::Builder::new()
        .name(format!("artha-driver-{}", config.id))
        .spawn(move || driver.run())
        .map_err(|e| ApiError::internal(format!("could not start the run driver: {e}")))?;
    Ok(active)
}

/// The engine step unit of a clock step.
pub fn step_unit(step: Option<ClockStep>) -> StepUnit {
    match step.unwrap_or(ClockStep::Minute) {
        ClockStep::Minute => StepUnit::Minute,
        ClockStep::Scan => StepUnit::Scan,
        ClockStep::Bucket => StepUnit::Bucket,
        ClockStep::Session => StepUnit::Session,
    }
}

impl ActiveRun {
    fn publish(&self, snap: Snapshot) {
        self.snapshot.store(Arc::new(snap));
    }

    fn update_bars(
        &self,
        view: artha_engine::KernelView<'_>,
    ) -> Vec<(
        artha_core::ids::SymbolId,
        artha_core::time::Timeframe,
        artha_core::market::Bar,
    )> {
        self.bars.write().update(&view, self.universe.len())
    }

    fn mark_finished(&self) {
        self.finished.store(true, Ordering::Release);
    }
}
