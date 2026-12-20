//! The single write connection: run records, event batches, truth and reports.

mod apply;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use artha_core::eval::BacktestReport;
use artha_core::{ids::RunId, run::RunInfo, run::RunStatus, time::Ts, truth::TruthSession};
use rusqlite::{Connection, OptionalExtension, params};

use crate::codec::{int, to_json, wire_str};
use crate::error::{StoreError, StoreResult};
use crate::reader::Reader;

pub use apply::ApplyStats;

/// Which output events of a run are stored (docs/03 §10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retention {
    /// Every stored table; `portfolio` thinned to one row per 5 virtual minutes plus session closes.
    Full,
    /// Backtest default: only `trades`, `summaries` and the session-close `portfolio` rows.
    Summary,
}

/// Per-run state the writer keeps between batches.
#[derive(Debug, Default)]
pub(crate) struct RunState {
    /// Retention override; `None` derives it from the run's mode.
    pub(crate) retention: Option<Retention>,
    /// The latest portfolio snapshot that was not stored (thinned out).
    pub(crate) pending_portfolio: Option<artha_core::ledger::PortfolioSnapshot>,
    /// 5-minute bucket index of the latest stored portfolio row.
    pub(crate) last_bucket: Option<i64>,
}

/// The one write connection of a database (docs/02 §6). Synchronous; run it on a dedicated thread.
pub struct Writer {
    conn: Connection,
    path: PathBuf,
    runs: HashMap<String, RunState>,
}

impl Writer {
    /// Opens or creates the database at `path` in WAL mode and applies pending migrations.
    pub fn open(path: impl AsRef<Path>) -> StoreResult<Self> {
        let path = path.as_ref().to_path_buf();
        let conn = crate::db::open_writer(&path)?;
        Ok(Self {
            conn,
            path,
            runs: HashMap::new(),
        })
    }

    /// The database file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Opens a new read-only [`Reader`] on the same database.
    pub fn reader(&self) -> StoreResult<Reader> {
        Reader::open(&self.path)
    }

    /// Inserts a new run record; `Conflict` if the id exists.
    pub fn create_run(&mut self, info: &RunInfo) -> StoreResult<()> {
        let c = &info.config;
        let n = self.conn.execute(
            "INSERT OR IGNORE INTO runs (run_id, mode, status, seed, label, config_hash, config_json,
               created_wall, clock_ms, sessions_done, last_seq, burn_in)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                c.id.as_str(),
                wire_str(&c.mode)?,
                wire_str(&info.status)?,
                // Seeds are stored bit-for-bit as i64 (SQLite has no unsigned integers).
                i64::from_le_bytes(c.seed.to_le_bytes()),
                c.label,
                c.config_hash,
                to_json(c)?,
                info.created_wall,
                info.clock.map(Ts::millis),
                info.sessions_done,
                int(info.last_seq)?,
                info.burn_in.as_ref().map(to_json).transpose()?,
            ],
        )?;
        if n == 0 {
            return Err(StoreError::Conflict(format!("run {} exists", c.id.as_str())));
        }
        self.runs.remove(c.id.as_str());
        Ok(())
    }

    /// Sets a run's status.
    pub fn set_run_status(&mut self, run: &RunId, status: RunStatus) -> StoreResult<()> {
        let n = self.conn.execute(
            "UPDATE runs SET status = ?2 WHERE run_id = ?1",
            params![run.as_str(), wire_str(&status)?],
        )?;
        found(n, run)
    }

    /// Marks a paper run `truth_revealed` (its hidden labels were shown before the clock passed their day).
    /// The mark is permanent: nothing clears it.
    pub fn set_truth_revealed(&mut self, run: &RunId) -> StoreResult<()> {
        let n = self.conn.execute(
            "UPDATE runs SET truth_revealed = 1 WHERE run_id = ?1",
            params![run.as_str()],
        )?;
        found(n, run)
    }

    /// Sets a run's label.
    pub fn set_run_label(&mut self, run: &RunId, label: Option<&str>) -> StoreResult<()> {
        let n = self.conn.execute(
            "UPDATE runs SET label = ?2 WHERE run_id = ?1",
            params![run.as_str(), label],
        )?;
        found(n, run)
    }

    /// Overrides which events of `run` are stored (`--keep-events` sets `Full` on a backtest).
    pub fn set_retention(&mut self, run: &RunId, retention: Retention) {
        self.runs.entry(run.as_str().to_owned()).or_default().retention = Some(retention);
    }

    /// Deletes a run and every row that belongs to it, in one transaction; `NotFound` if absent.
    pub fn delete_run(&mut self, run: &RunId) -> StoreResult<()> {
        let tx = self.conn.transaction()?;
        let n = tx.execute("DELETE FROM runs WHERE run_id = ?1", [run.as_str()])?;
        if n == 0 {
            return Err(StoreError::NotFound(format!("run {}", run.as_str())));
        }
        for table in RUN_TABLES {
            tx.execute(&format!("DELETE FROM {table} WHERE run_id = ?1"), [run.as_str()])?;
        }
        tx.commit()?;
        self.runs.remove(run.as_str());
        Ok(())
    }

    /// Stores (or replaces) the truth labels of one session. Written by the shell; never read by the kernel.
    pub fn put_truth(&mut self, run: &RunId, truth: &TruthSession) -> StoreResult<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO truth (run_id, day, json) VALUES (?1, ?2, ?3)",
            params![run.as_str(), wire_str(&truth.day)?, to_json(truth)?],
        )?;
        Ok(())
    }

    /// Stores (or replaces) a backtest report.
    pub fn put_report(&mut self, report: &BacktestReport, created_wall: &str) -> StoreResult<()> {
        self.conn.execute(
            "INSERT INTO reports (report_id, kind, created_wall, config_hash, json)
             VALUES (?1, 'backtest', ?2, ?3, ?4)
             ON CONFLICT (report_id) DO UPDATE SET config_hash = excluded.config_hash, json = excluded.json",
            params![
                report.report_id,
                created_wall,
                report.config_hash,
                to_json(report)?
            ],
        )?;
        Ok(())
    }

    /// Deletes a report and, when `with_runs`, the runs of its seeds; `NotFound` if absent.
    pub fn delete_report(&mut self, report_id: &str, with_runs: bool) -> StoreResult<()> {
        let json: Option<String> = self
            .conn
            .query_row(
                "SELECT json FROM reports WHERE report_id = ?1",
                [report_id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(json) = json else {
            return Err(StoreError::NotFound(format!("report {report_id}")));
        };
        if with_runs {
            let report: BacktestReport = crate::codec::from_json(&json)?;
            for seed in &report.seeds {
                match self.delete_run(&seed.run_id) {
                    Ok(()) | Err(StoreError::NotFound(_)) => {}
                    Err(e) => return Err(e),
                }
            }
        }
        self.conn
            .execute("DELETE FROM reports WHERE report_id = ?1", [report_id])?;
        Ok(())
    }
}

/// Every run-scoped table other than `runs`.
pub(crate) const RUN_TABLES: [&str; 17] = [
    "plans",
    "abstentions",
    "allocations",
    "decisions",
    "orders",
    "fills",
    "ledger",
    "positions",
    "trades",
    "portfolio",
    "screener",
    "inference",
    "regimes",
    "faults",
    "resolutions",
    "truth",
    "summaries",
];

/// `NotFound` when an update touched no row.
fn found(n: usize, run: &RunId) -> StoreResult<()> {
    if n == 0 {
        Err(StoreError::NotFound(format!("run {}", run.as_str())))
    } else {
        Ok(())
    }
}
