//! Read-only connections: typed, paginated queries for the list and detail endpoints of docs/04.

mod filters;
mod series;
mod trading;

use std::path::Path;

use artha_core::eval::BacktestReport;
use artha_core::ids::{RunId, SymbolId};
use artha_core::run::RunInfo;
use artha_core::time::{TradingDay, Ts};
use artha_core::truth::{TruthSession, TruthSymbolDay};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, Row, params_from_iter};
use serde::de::DeserializeOwned;

use crate::codec::{from_json, uint, uint32, wire_str};
use crate::error::{StoreError, StoreResult};
use crate::page::{self, KEY_SEP, Page, Paged};

pub use filters::{
    AbstentionFilter, DecisionFilter, FillFilter, LedgerFilter, OrderFilter, PlanFilter, PortfolioEvery,
    RunFilter, ShadowFilter, TimeRange, TradeFilter,
};
pub use series::{DaySummary, ScreenerScan};
pub use trading::{OrderDetail, PlanTrail, StrategyCounts};

/// A read-only connection. Never blocks the writer (WAL); open one per reading thread.
pub struct Reader {
    conn: Connection,
}

impl Reader {
    /// Opens a read-only connection to an existing, migrated database.
    pub fn open(path: impl AsRef<Path>) -> StoreResult<Self> {
        Ok(Self {
            conn: crate::db::open_reader(path.as_ref())?,
        })
    }

    /// One run; `None` if it does not exist.
    pub fn run(&self, run: &RunId) -> StoreResult<Option<RunInfo>> {
        let mut st = self
            .conn
            .prepare_cached(&format!("SELECT {RUN_COLS} FROM runs WHERE run_id = ?1"))?;
        let row = st.query_row([run.as_str()], raw_run).optional()?;
        row.map(RawRun::into_info).transpose()
    }

    /// Runs, newest first (by creation time, then id), filtered by mode and status.
    pub fn runs(&self, filter: &RunFilter, page: &Page) -> StoreResult<Paged<RunInfo>> {
        let mut w = Where::default();
        if let Some(m) = filter.mode {
            w.eq("mode", Value::Text(wire_str(&m)?));
        }
        if let Some(s) = filter.status {
            w.eq("status", Value::Text(wire_str(&s)?));
        }
        let rows = composite_page(
            &self.conn,
            "runs",
            "runs",
            "created_wall",
            "run_id",
            RUN_COLS,
            w,
            page,
            raw_run,
        )?;
        let (next_cursor, total) = (rows.next_cursor, rows.total);
        let items = rows
            .items
            .into_iter()
            .map(RawRun::into_info)
            .collect::<StoreResult<_>>()?;
        Ok(Paged {
            items,
            next_cursor,
            total,
        })
    }

    /// One backtest report; `None` if it does not exist.
    pub fn report(&self, report_id: &str) -> StoreResult<Option<BacktestReport>> {
        let json: Option<String> = self
            .conn
            .prepare_cached("SELECT json FROM reports WHERE report_id = ?1")?
            .query_row([report_id], |r| r.get(0))
            .optional()?;
        json.as_deref().map(from_json).transpose()
    }

    /// Backtest reports, newest first.
    pub fn reports(&self, page: &Page) -> StoreResult<Paged<BacktestReport>> {
        let rows = composite_page(
            &self.conn,
            "reports",
            "reports",
            "created_wall",
            "report_id",
            "json",
            Where::unscoped(),
            page,
            |r| r.get::<_, String>(0),
        )?;
        let items = rows
            .items
            .iter()
            .map(|j| from_json(j))
            .collect::<StoreResult<_>>()?;
        Ok(Paged {
            items,
            next_cursor: rows.next_cursor,
            total: rows.total,
        })
    }

    /// The truth labels of one session (for the shell's truth endpoints; never for the kernel).
    pub fn truth(&self, run: &RunId, day: TradingDay) -> StoreResult<Option<TruthSession>> {
        self.json_opt(
            "SELECT json FROM truth WHERE run_id = ?1 AND day = ?2",
            &[Value::Text(run.as_str().into()), Value::Text(wire_str(&day)?)],
        )
    }

    /// The truth labels of one symbol on one day.
    pub fn truth_symbol(
        &self,
        run: &RunId,
        day: TradingDay,
        symbol: SymbolId,
    ) -> StoreResult<Option<TruthSymbolDay>> {
        Ok(self
            .truth(run, day)?
            .and_then(|t| t.symbols.into_iter().find(|s| s.symbol == symbol)))
    }

    /// Days with stored truth, oldest first.
    pub fn truth_days(&self, run: &RunId) -> StoreResult<Vec<TradingDay>> {
        let mut st = self
            .conn
            .prepare_cached("SELECT day FROM truth WHERE run_id = ?1 ORDER BY day")?;
        let days = st.query_map([run.as_str()], |r| r.get::<_, String>(0))?;
        days.map(|d| Ok(serde_json::from_value(serde_json::Value::String(d?))?))
            .collect()
    }

    /// First row's JSON column decoded, or `None`.
    fn json_opt<T: DeserializeOwned>(&self, sql: &str, args: &[Value]) -> StoreResult<Option<T>> {
        let json: Option<String> = self
            .conn
            .prepare_cached(sql)?
            .query_row(params_from_iter(args.iter()), |r| r.get(0))
            .optional()?;
        json.as_deref().map(from_json).transpose()
    }

    /// Every row's JSON column decoded, in query order.
    fn json_all<T: DeserializeOwned>(&self, sql: &str, args: &[Value]) -> StoreResult<Vec<T>> {
        let mut st = self.conn.prepare_cached(sql)?;
        let rows = st.query_map(params_from_iter(args.iter()), |r| r.get::<_, String>(0))?;
        rows.map(|j| from_json(&j?)).collect()
    }

    /// A page of an integer-keyed, run-scoped table, newest (largest key) first.
    fn int_page<T: DeserializeOwned>(
        &self,
        list: &str,
        table: &str,
        key: &str,
        mut w: Where,
        page: &Page,
    ) -> StoreResult<Paged<T>> {
        let total = count(&self.conn, table, &w)?;
        if let Some(c) = &page.cursor {
            let k = page::decode_int(list, c)?;
            w.raw(&format!("{key} < ?"), vec![Value::Integer(k)]);
        }
        let limit = page.effective_limit() as usize;
        let sql = format!(
            "SELECT {key}, json FROM {table} WHERE {} ORDER BY {key} DESC LIMIT {} OFFSET {}",
            w.sql(),
            limit + 1,
            page.offset.unwrap_or(0)
        );
        let mut st = self.conn.prepare_cached(&sql)?;
        let rows = st.query_map(params_from_iter(w.args.iter()), |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?;
        let mut rows = rows.collect::<Result<Vec<_>, _>>()?;
        let next_cursor = if rows.len() > limit {
            rows.truncate(limit);
            rows.last().map(|(k, _)| page::encode(list, &k.to_string()))
        } else {
            None
        };
        let items = rows
            .iter()
            .map(|(_, j)| from_json(j))
            .collect::<StoreResult<_>>()?;
        Ok(Paged {
            items,
            next_cursor,
            total,
        })
    }
}

/// Rows of `table` matching `w`.
fn count(conn: &Connection, table: &str, w: &Where) -> StoreResult<u64> {
    let n: i64 = conn
        .prepare_cached(&format!("SELECT COUNT(*) FROM {table} WHERE {}", w.sql()))?
        .query_row(params_from_iter(w.args.iter()), |r| r.get(0))?;
    Ok(u64::try_from(n).unwrap_or(0))
}

/// A `WHERE` clause under construction with positional arguments.
#[derive(Debug, Default)]
pub(crate) struct Where {
    conds: Vec<String>,
    args: Vec<Value>,
}

impl Where {
    /// `run_id = ?` as the first condition.
    pub(crate) fn run(run: &RunId) -> Self {
        let mut w = Self::default();
        w.eq("run_id", Value::Text(run.as_str().to_owned()));
        w
    }

    /// No scoping condition.
    pub(crate) fn unscoped() -> Self {
        Self::default()
    }

    /// `col = ?`.
    pub(crate) fn eq(&mut self, col: &str, v: Value) {
        self.raw(&format!("{col} = ?"), vec![v]);
    }

    /// Any condition with its arguments in placeholder order.
    pub(crate) fn raw(&mut self, cond: &str, args: Vec<Value>) {
        self.conds.push(cond.to_owned());
        self.args.extend(args);
    }

    /// The clause text (`1` when empty).
    pub(crate) fn sql(&self) -> String {
        if self.conds.is_empty() {
            "1".to_owned()
        } else {
            self.conds.join(" AND ")
        }
    }
}

/// A page keyed by `(a, b)` text columns, largest first.
#[allow(clippy::too_many_arguments)]
fn composite_page<T>(
    conn: &Connection,
    list: &str,
    table: &str,
    a: &str,
    b: &str,
    cols: &str,
    mut w: Where,
    page: &Page,
    map: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> StoreResult<Paged<T>> {
    let mut map = map;
    let total = count(conn, table, &w)?;
    if let Some(c) = &page.cursor {
        let key = page::decode(list, c)?;
        let (ka, kb) = key
            .split_once(KEY_SEP)
            .ok_or_else(|| StoreError::InvalidCursor(format!("not a cursor of `{list}`")))?;
        w.raw(
            &format!("({a} < ? OR ({a} = ? AND {b} < ?))"),
            vec![
                Value::Text(ka.into()),
                Value::Text(ka.into()),
                Value::Text(kb.into()),
            ],
        );
    }
    let limit = page.effective_limit() as usize;
    let sql = format!(
        "SELECT {cols}, {a}, {b} FROM {table} WHERE {} ORDER BY {a} DESC, {b} DESC LIMIT {} OFFSET {}",
        w.sql(),
        limit + 1,
        page.offset.unwrap_or(0)
    );
    let ncols = cols.split(',').count();
    let mut st = conn.prepare_cached(&sql)?;
    let mut out = Vec::new();
    let mut last = None;
    let mut rows = st.query(params_from_iter(w.args.iter()))?;
    while let Some(r) = rows.next()? {
        if out.len() == limit {
            let next =
                last.map(|(ka, kb): (String, String)| page::encode(list, &format!("{ka}{KEY_SEP}{kb}")));
            return Ok(Paged {
                items: out,
                next_cursor: next,
                total,
            });
        }
        last = Some((r.get(ncols)?, r.get(ncols + 1)?));
        out.push(map(r)?);
    }
    Ok(Paged {
        items: out,
        next_cursor: None,
        total,
    })
}

/// Columns of `runs` read into [`RunInfo`].
const RUN_COLS: &str =
    "status, label, config_json, created_wall, clock_ms, sessions_done, last_seq, burn_in, truth_revealed";

/// A `runs` row before decoding.
struct RawRun {
    status: String,
    label: Option<String>,
    config_json: String,
    created_wall: String,
    clock_ms: Option<i64>,
    sessions_done: i64,
    last_seq: i64,
    burn_in: Option<String>,
    truth_revealed: bool,
}

/// Reads [`RUN_COLS`] from a row.
fn raw_run(r: &Row<'_>) -> rusqlite::Result<RawRun> {
    Ok(RawRun {
        status: r.get(0)?,
        label: r.get(1)?,
        config_json: r.get(2)?,
        created_wall: r.get(3)?,
        clock_ms: r.get(4)?,
        sessions_done: r.get(5)?,
        last_seq: r.get(6)?,
        burn_in: r.get(7)?,
        truth_revealed: r.get(8)?,
    })
}

impl RawRun {
    /// Decodes the row; the `label` column wins over the label inside the stored config.
    fn into_info(self) -> StoreResult<RunInfo> {
        let mut config: artha_core::run::RunConfig = from_json(&self.config_json)?;
        config.label = self.label;
        Ok(RunInfo {
            config,
            status: serde_json::from_value(serde_json::Value::String(self.status))?,
            created_wall: self.created_wall,
            clock: self.clock_ms.map(Ts),
            sessions_done: uint32(self.sessions_done)?,
            last_seq: uint(self.last_seq)?,
            burn_in: self.burn_in.as_deref().map(from_json).transpose()?,
            truth_revealed: self.truth_revealed,
        })
    }
}
