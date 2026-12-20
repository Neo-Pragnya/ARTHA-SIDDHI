//! The REST endpoints of docs/04, one module per section, and the helpers they share.

pub mod backtests;
pub mod cases;
pub mod evaluation;
pub mod market;
pub mod plans;
pub mod portfolio;
pub mod runs;
pub mod screener;
pub mod system;

use crate::driver::ActiveRun;
use crate::driver::snapshot::Snapshot;
use crate::envelope::{CommandAck, Envelope, Meta};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use artha_core::events::Command;
use artha_core::ids::{RunId, SymbolId};
use artha_core::market::Universe;
use artha_core::run::{RunInfo, RunStatus};
use artha_core::time::Ts;
use axum::Json;
use axum::http::StatusCode;
use std::sync::Arc;

/// A `200` JSON envelope.
pub type Ok200<T> = Json<Envelope<T>>;

/// Wraps `data` in an envelope.
pub fn ok<T>(data: T, meta: Meta) -> Json<Envelope<T>> {
    Json(Envelope::new(data, meta))
}

/// A run named by a path, with the active run when it is the one.
pub struct RunCtx {
    /// The stored run record, refreshed from the snapshot for the active run.
    pub info: RunInfo,
    /// The active run, when the path names it.
    pub active: Option<Arc<ActiveRun>>,
}

impl RunCtx {
    /// Run id.
    pub fn id(&self) -> &RunId {
        &self.info.config.id
    }

    /// The latest snapshot of the active run.
    pub fn snapshot(&self) -> Option<Arc<Snapshot>> {
        self.active.as_ref().map(|a| a.snapshot())
    }

    /// The run's virtual clock.
    pub fn clock(&self) -> Option<Ts> {
        self.info.clock
    }

    /// Meta of this run.
    pub fn meta(&self) -> Meta {
        Meta::run(self.id(), self.info.config.mode, self.clock())
    }

    /// The active run when it can still step; `conflict` otherwise.
    pub fn live(&self) -> ApiResult<&Arc<ActiveRun>> {
        match &self.active {
            Some(a) if a.is_live() => Ok(a),
            _ => Err(ApiError::conflict("the run is not the active, running paper run")),
        }
    }

    /// Sessions whose data exist up to the clock (the session in progress included).
    pub fn sessions_seen(&self) -> u32 {
        let in_progress = self
            .snapshot()
            .is_some_and(|s| s.clock.sessions_done < s.clock.sessions && s.clock.now.is_some());
        let extra = u32::from(
            in_progress || (self.info.status == RunStatus::Interrupted && self.info.clock.is_some()),
        );
        (self.info.sessions_done + extra).min(self.info.config.sessions)
    }

    /// Queues a command on the active run; the `202` acknowledgement.
    pub fn command(&self, cmd: Command) -> ApiResult<(StatusCode, Ok200<CommandAck>)> {
        let run = self.live()?;
        let applies_after = run.snapshot().clock.now;
        run.send(crate::driver::DriverMsg::Command(cmd))?;
        Ok((
            StatusCode::ACCEPTED,
            ok(
                CommandAck {
                    accepted: true,
                    applies_after,
                },
                self.meta(),
            ),
        ))
    }
}

/// Resolves `{run_id}` (`current` = the active paper run).
pub async fn resolve(state: &AppState, run_id: &str) -> ApiResult<RunCtx> {
    let active = state.active();
    let id = if run_id == "current" {
        match &active {
            Some(a) => a.config.id.clone(),
            None => return Err(ApiError::not_found("there is no active paper run")),
        }
    } else {
        RunId::new(run_id)
    };
    let active = active.filter(|a| a.config.id == id);
    let rid = id.clone();
    let stored = state.0.readers.read(move |r| r.run(&rid)).await?;
    let mut info = match (stored, &active) {
        (Some(i), _) => i,
        (None, Some(a)) => crate::state::new_run_info((*a.config).clone(), RunStatus::Created),
        (None, None) => return Err(ApiError::not_found(format!("run {id} not found"))),
    };
    if let Some(a) = &active {
        let s = a.snapshot();
        info.status = s.clock.status;
        info.clock = s.clock.now;
        info.sessions_done = s.clock.sessions_done;
        info.last_seq = s.last_seq;
    }
    Ok(RunCtx { info, active })
}

/// The universe of a run (the active run's, or rebuilt from its configuration).
pub async fn universe(state: &AppState, ctx: &RunCtx) -> ApiResult<Arc<Universe>> {
    if let Some(a) = &ctx.active {
        return Ok(Arc::clone(&a.universe));
    }
    state.0.regen.universe(&ctx.info.config).await
}

/// The symbol of an upper-case ticker; `not_found` when the universe has no such ticker.
pub fn symbol_of(universe: &Universe, ticker: &str) -> ApiResult<SymbolId> {
    universe
        .by_ticker(ticker)
        .map(|s| s.id)
        .ok_or_else(|| ApiError::not_found(format!("unknown ticker {ticker}")))
}

/// An optional ticker filter resolved to a symbol.
pub fn symbol_filter(universe: &Universe, ticker: Option<&str>) -> ApiResult<Option<SymbolId>> {
    ticker.map(|t| symbol_of(universe, t)).transpose()
}
