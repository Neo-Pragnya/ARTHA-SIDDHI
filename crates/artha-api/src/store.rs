//! The store writer task and the pool of read connections (docs/02 §6).
//!
//! One thread owns the [`Writer`]; everything that writes sends it a message over a bounded channel.
//! Event batches are never dropped: a full channel makes the sender (the run driver, a backtest
//! worker) wait. Handlers read through [`ReaderPool`] on blocking tasks.

use crate::error::{ApiError, ApiResult};
use artha_core::events::OutputEvent;
use artha_core::ids::RunId;
use artha_store::{Reader, StoreResult, Writer};
use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::{mpsc, oneshot};

/// Capacity of the writer's channel, in messages.
pub const STORE_QUEUE: usize = 256;

type Job = Box<dyn FnOnce(&mut Writer) + Send>;

enum StoreMsg {
    Apply { run: RunId, events: Vec<OutputEvent> },
    Call(Job),
}

/// Counters of the writer, for `/metrics`.
#[derive(Debug, Default)]
pub struct StoreCounters {
    /// Events sent to the writer.
    pub sent: AtomicU64,
    /// Events the writer has committed (or skipped as replays).
    pub committed: AtomicU64,
    /// Batches that failed to apply.
    pub failures: AtomicU64,
}

/// Handle to the store writer thread. Cheap to clone.
#[derive(Clone)]
pub struct StoreHandle {
    tx: mpsc::Sender<StoreMsg>,
    path: PathBuf,
    counters: Arc<StoreCounters>,
}

impl std::fmt::Debug for StoreHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoreHandle")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl StoreHandle {
    /// Opens (or creates) the database at `path` and starts the writer thread.
    pub fn open(path: impl AsRef<Path>) -> StoreResult<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| artha_store::StoreError::Setup(e.to_string()))?;
        }
        let mut writer = Writer::open(&path)?;
        let (tx, mut rx) = mpsc::channel::<StoreMsg>(STORE_QUEUE);
        let counters = Arc::new(StoreCounters::default());
        let c = Arc::clone(&counters);
        std::thread::Builder::new()
            .name("artha-store-writer".into())
            .spawn(move || {
                while let Some(msg) = rx.blocking_recv() {
                    match msg {
                        StoreMsg::Apply { run, events } => {
                            let n = events.len() as u64;
                            if let Err(e) = writer.apply(&run, &events) {
                                c.failures.fetch_add(1, Ordering::Relaxed);
                                tracing::error!(run = %run, "store apply failed: {e}");
                            }
                            c.committed.fetch_add(n, Ordering::Relaxed);
                        }
                        StoreMsg::Call(job) => job(&mut writer),
                    }
                }
            })
            .map_err(|e| artha_store::StoreError::Setup(e.to_string()))?;
        Ok(Self { tx, path, counters })
    }

    /// The database file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Writer counters.
    pub fn counters(&self) -> &StoreCounters {
        &self.counters
    }

    /// Messages waiting in the writer's channel.
    pub fn queue_depth(&self) -> u64 {
        (STORE_QUEUE - self.tx.capacity()) as u64
    }

    /// Sends a batch from a plain thread; waits while the channel is full (back-pressure).
    pub fn apply_blocking(&self, run: &RunId, events: Vec<OutputEvent>) {
        if events.is_empty() {
            return;
        }
        self.counters
            .sent
            .fetch_add(events.len() as u64, Ordering::Relaxed);
        if self
            .tx
            .blocking_send(StoreMsg::Apply {
                run: run.clone(),
                events,
            })
            .is_err()
        {
            tracing::error!("store writer has stopped; a batch was not stored");
        }
    }

    /// Runs `f` on the writer thread from a plain thread and waits for its result.
    pub fn call_blocking<R: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Writer) -> R + Send + 'static,
    ) -> Result<R, ApiError> {
        let (tx, rx) = oneshot::channel();
        let job: Job = Box::new(move |w| {
            let _ = tx.send(f(w));
        });
        self.tx
            .blocking_send(StoreMsg::Call(job))
            .map_err(|_| ApiError::internal("store writer has stopped"))?;
        rx.blocking_recv()
            .map_err(|_| ApiError::internal("store writer dropped a reply"))
    }

    /// Runs `f` on the writer thread from async code and awaits its result.
    pub async fn call<R: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Writer) -> R + Send + 'static,
    ) -> Result<R, ApiError> {
        let (tx, rx) = oneshot::channel();
        let job: Job = Box::new(move |w| {
            let _ = tx.send(f(w));
        });
        self.tx
            .send(StoreMsg::Call(job))
            .await
            .map_err(|_| ApiError::internal("store writer has stopped"))?;
        rx.await
            .map_err(|_| ApiError::internal("store writer dropped a reply"))
    }

    /// Waits until every message sent before this call has been handled (from async code).
    pub async fn flush(&self) -> Result<(), ApiError> {
        self.call(|_| ()).await
    }

    /// Waits until every message sent before this call has been handled (from a plain thread).
    pub fn flush_blocking(&self) -> Result<(), ApiError> {
        self.call_blocking(|_| ())
    }
}

/// Read-only connections, reused across requests.
#[derive(Clone)]
pub struct ReaderPool {
    path: PathBuf,
    idle: Arc<Mutex<Vec<Reader>>>,
}

impl std::fmt::Debug for ReaderPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReaderPool")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl ReaderPool {
    /// A pool for the database at `path` (which must exist and be migrated).
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            idle: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Runs `f` with a reader on a blocking task.
    pub async fn read<R: Send + 'static>(
        &self,
        f: impl FnOnce(&Reader) -> StoreResult<R> + Send + 'static,
    ) -> ApiResult<R> {
        let pool = self.clone();
        tokio::task::spawn_blocking(move || pool.read_blocking(f))
            .await
            .map_err(|e| ApiError::internal(format!("reader task failed: {e}")))?
    }

    /// Runs `f` with a reader on the calling thread.
    pub fn read_blocking<R>(&self, f: impl FnOnce(&Reader) -> StoreResult<R>) -> ApiResult<R> {
        let reader = match self.idle.lock().pop() {
            Some(r) => r,
            None => Reader::open(&self.path)?,
        };
        let out = f(&reader);
        let mut idle = self.idle.lock();
        if idle.len() < 16 {
            idle.push(reader);
        }
        Ok(out?)
    }
}
