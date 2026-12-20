//! `artha-store` — SQLite persistence of runs, output events and reports.
//!
//! Kind: shell (may use files). See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule.
//!
//! The API is synchronous (rusqlite). One [`Writer`] owns the single write connection and is
//! meant to live on a dedicated thread; any number of [`Reader`]s, each with its own read-only
//! connection, serve queries (from blocking tasks). The database runs in WAL mode, so readers
//! never block the writer and always see the last committed batch.
//!
//! ```no_run
//! use artha_store::{Page, PlanFilter, Writer};
//! # fn demo(info: artha_core::run::RunInfo, events: Vec<artha_core::events::OutputEvent>) -> artha_store::StoreResult<()> {
//! let mut w = Writer::open("data/artha.db")?;
//! w.create_run(&info)?;
//! w.apply(&info.config.id, &events)?;                 // one transaction per kernel step
//! let r = w.reader()?;                                 // or Reader::open(path) on another thread
//! let page = r.plans(&info.config.id, &PlanFilter::default(), &Page::default())?;
//! # let _ = page; Ok(()) }
//! ```
#![cfg_attr(test, allow(clippy::float_cmp))]

mod codec;
mod db;
mod error;
mod page;
mod reader;
mod writer;

pub use db::SCHEMA_VERSION;
pub use error::{StoreError, StoreResult};
pub use page::{DEFAULT_LIMIT, MAX_LIMIT, Page, Paged};
pub use reader::{
    AbstentionFilter, DaySummary, DecisionFilter, FillFilter, LedgerFilter, OrderDetail, OrderFilter,
    PlanFilter, PlanTrail, PortfolioEvery, Reader, RunFilter, ScreenerScan, ShadowFilter, StrategyCounts,
    TimeRange, TradeFilter,
};
pub use writer::{ApplyStats, Retention, Writer};
