//! Time series: portfolio, screener scans, regimes, inference, faults and session summaries.

use artha_core::eval::EvalSummary;
use artha_core::events::OutputEvent;
use artha_core::ids::{RunId, SymbolId};
use artha_core::inference::{InferenceResult, MarketRegime};
use artha_core::ledger::PortfolioSnapshot;
use artha_core::screener::ScreenerCandidate;
use artha_core::time::{TradingDay, Ts};
use rusqlite::OptionalExtension;
use rusqlite::types::Value;
use serde::Serialize;

use super::filters::{PortfolioEvery, TimeRange};
use super::{Reader, Where};
use crate::codec::from_json;
use crate::error::StoreResult;
use crate::page::{Page, Paged};

/// One stored screener scan.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScreenerScan {
    /// Scan time (the output event's time).
    pub as_of: Ts,
    /// Candidates as emitted: eligible ranked first, then rejected.
    pub candidates: Vec<ScreenerCandidate>,
}

/// One end-of-session summary.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DaySummary {
    /// Trading day.
    pub day: TradingDay,
    /// The summary emitted at that session's close.
    pub summary: EvalSummary,
}

/// `[run, from, to]` arguments.
fn ranged(run: &RunId, r: TimeRange) -> [Value; 3] {
    let (lo, hi) = r.bounds();
    [
        Value::Text(run.as_str().to_owned()),
        Value::Integer(lo),
        Value::Integer(hi),
    ]
}

impl Reader {
    /// The latest stored portfolio snapshot.
    pub fn portfolio_latest(&self, run: &RunId) -> StoreResult<Option<PortfolioSnapshot>> {
        self.json_opt(
            "SELECT json FROM portfolio WHERE run_id = ?1 ORDER BY ts_ms DESC LIMIT 1",
            &[Value::Text(run.as_str().into())],
        )
    }

    /// Portfolio snapshots in `range`, oldest first.
    pub fn portfolio_history(
        &self,
        run: &RunId,
        range: TimeRange,
        every: PortfolioEvery,
    ) -> StoreResult<Vec<PortfolioSnapshot>> {
        let sql = match every {
            PortfolioEvery::FiveMinutes => {
                "SELECT json FROM portfolio WHERE run_id = ?1 AND ts_ms BETWEEN ?2 AND ?3 ORDER BY ts_ms"
            }
            PortfolioEvery::Session => {
                "SELECT json FROM portfolio WHERE run_id = ?1 AND ts_ms BETWEEN ?2 AND ?3 AND at_close = 1 ORDER BY ts_ms"
            }
        };
        self.json_all(sql, &ranged(run, range))
    }

    /// The latest scan at or before `at` (`None` = the latest of all).
    pub fn screener_at(&self, run: &RunId, at: Option<Ts>) -> StoreResult<Option<ScreenerScan>> {
        let hi = at.map_or(i64::MAX, |t| t.0);
        let row: Option<(i64, String)> = self
            .conn
            .prepare_cached(
                "SELECT ts_ms, json FROM screener WHERE run_id = ?1 AND ts_ms <= ?2 ORDER BY ts_ms DESC LIMIT 1",
            )?
            .query_row(rusqlite::params![run.as_str(), hi], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        row.map(|(ts, j)| {
            Ok(ScreenerScan {
                as_of: Ts(ts),
                candidates: from_json(&j)?,
            })
        })
        .transpose()
    }

    /// Scan times in `range`, oldest first (`/screener/history`).
    pub fn screener_times(&self, run: &RunId, range: TimeRange) -> StoreResult<Vec<Ts>> {
        let mut st = self.conn.prepare_cached(
            "SELECT ts_ms FROM screener WHERE run_id = ?1 AND ts_ms BETWEEN ?2 AND ?3 ORDER BY ts_ms",
        )?;
        let rows = st.query_map(rusqlite::params_from_iter(ranged(run, range).iter()), |r| {
            r.get::<_, i64>(0)
        })?;
        Ok(rows.map(|t| t.map(Ts)).collect::<Result<_, _>>()?)
    }

    /// The latest market regime.
    pub fn regime_latest(&self, run: &RunId) -> StoreResult<Option<MarketRegime>> {
        self.json_opt(
            "SELECT json FROM regimes WHERE run_id = ?1 ORDER BY ts_ms DESC LIMIT 1",
            &[Value::Text(run.as_str().into())],
        )
    }

    /// Market regimes in `range`, oldest first.
    pub fn regime_history(&self, run: &RunId, range: TimeRange) -> StoreResult<Vec<MarketRegime>> {
        self.json_all(
            "SELECT json FROM regimes WHERE run_id = ?1 AND ts_ms BETWEEN ?2 AND ?3 ORDER BY ts_ms",
            &ranged(run, range),
        )
    }

    /// The latest inference result of one symbol.
    pub fn inference_latest(&self, run: &RunId, symbol: SymbolId) -> StoreResult<Option<InferenceResult>> {
        self.json_opt(
            "SELECT json FROM inference WHERE run_id = ?1 AND symbol_id = ?2 ORDER BY ts_ms DESC LIMIT 1",
            &[Value::Text(run.as_str().into()), Value::Integer(symbol.0.into())],
        )
    }

    /// Inference results of one symbol in `range`, oldest first.
    pub fn inference_history(
        &self,
        run: &RunId,
        symbol: SymbolId,
        range: TimeRange,
    ) -> StoreResult<Vec<InferenceResult>> {
        let [r, lo, hi] = ranged(run, range);
        self.json_all(
            "SELECT json FROM inference WHERE run_id = ?1 AND symbol_id = ?2 AND ts_ms BETWEEN ?3 AND ?4 ORDER BY ts_ms",
            &[r, Value::Integer(symbol.0.into()), lo, hi],
        )
    }

    /// Data faults (the whole output event), newest first.
    pub fn faults(&self, run: &RunId, page: &Page) -> StoreResult<Paged<OutputEvent>> {
        self.int_page("faults", "faults", "seq", Where::run(run), page)
    }

    /// End-of-session summaries, oldest first.
    pub fn summaries(&self, run: &RunId) -> StoreResult<Vec<DaySummary>> {
        let mut st = self
            .conn
            .prepare_cached("SELECT day, json FROM summaries WHERE run_id = ?1 ORDER BY day")?;
        let rows = st.query_map([run.as_str()], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        rows.map(|row| {
            let (day, json) = row?;
            Ok(DaySummary {
                day: serde_json::from_value(serde_json::Value::String(day))?,
                summary: from_json(&json)?,
            })
        })
        .collect()
    }

    /// The latest end-of-session summary.
    pub fn summary_latest(&self, run: &RunId) -> StoreResult<Option<DaySummary>> {
        let mut st = self
            .conn
            .prepare_cached("SELECT day, json FROM summaries WHERE run_id = ?1 ORDER BY day DESC LIMIT 1")?;
        let mut rows = st.query_map([run.as_str()], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        match rows.next() {
            Some(row) => {
                let (day, json) = row?;
                Ok(Some(DaySummary {
                    day: serde_json::from_value(serde_json::Value::String(day))?,
                    summary: from_json(&json)?,
                }))
            }
            None => Ok(None),
        }
    }
}
