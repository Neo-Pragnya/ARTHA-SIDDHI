//! System endpoints (docs/04 §2): health, meta, metrics, configuration defaults, the contract.

use super::{Ok200, ok};
use crate::dto::{ActiveRunSummary, CalendarBounds, ConfigDefaults, Health, MetaInfo, Metrics};
use crate::envelope::{Envelope, Meta};
use crate::error::ErrorBody;
use crate::state::AppState;
use artha_core::calendar::{TABLE_FIRST_YEAR, TABLE_LAST_YEAR};
use artha_core::config::MARKET_MODEL_VERSION;
use artha_core::features::FEATURE_SCHEMA;
use artha_core::run::RunMode;
use artha_core::time::TradingDay;
use axum::extract::State;
use axum::response::IntoResponse;
use std::sync::atomic::Ordering;

/// Liveness.
#[utoipa::path(get, path = "/api/v1/health", tag = "system",
    responses((status = 200, description = "The server answers", body = Envelope<Health>)))]
pub async fn health(State(state): State<AppState>) -> Ok200<Health> {
    ok(
        Health {
            ok: true,
            version: state.options().version.clone(),
        },
        Meta::system(),
    )
}

/// Build, schema and calendar information, and the active run.
#[utoipa::path(get, path = "/api/v1/meta", tag = "system",
    responses((status = 200, description = "Server metadata", body = Envelope<MetaInfo>)))]
pub async fn meta(State(state): State<AppState>) -> Ok200<MetaInfo> {
    let active = state.active();
    let active_run = active.as_ref().map(|a| {
        let s = a.snapshot();
        ActiveRunSummary {
            run_id: a.config.id.clone(),
            status: s.clock.status,
            mode: RunMode::Paper,
            clock: s.clock.now,
            sessions_done: s.clock.sessions_done,
            sessions: s.clock.sessions,
            truth_revealed: s.truth_revealed,
        }
    });
    let exercise = active.as_ref().map_or(
        state.0.defaults.preset == Some(artha_core::run::Preset::Exercise),
        |a| a.config.is_exercise(),
    );
    let null_market = active.as_ref().map_or(
        state.0.defaults.market_preset.map_or(
            state.0.defaults.market.drift_scale,
            artha_core::config::MarketPreset::drift_scale,
        ) == 0.0,
        |a| a.config.is_null_market(),
    );
    let universe_size = active
        .as_ref()
        .map_or(state.0.defaults.market.universe_size, |a| a.universe.len() as u32);
    let first = TradingDay::from_ymd(TABLE_FIRST_YEAR, 1, 1);
    let last = TradingDay::from_ymd(TABLE_LAST_YEAR, 12, 31);
    let calendar = match (first, last) {
        (Some(first_day), Some(last_day)) => CalendarBounds { first_day, last_day },
        _ => CalendarBounds {
            first_day: crate::state::default_start_day(),
            last_day: crate::state::default_start_day(),
        },
    };
    let mut meta = Meta::system();
    if let Some(a) = &active_run {
        meta.run_id = Some(a.run_id.clone());
        meta.clock = a.clock;
    }
    ok(
        MetaInfo {
            version: state.options().version.clone(),
            feature_schema: FEATURE_SCHEMA,
            market_model_version: MARKET_MODEL_VERSION,
            active_run,
            universe_size,
            calendar,
            notice: artha_core::eval::notice_for(exercise, null_market),
            exercise,
        },
        meta,
    )
}

/// Step timings, queue depths and client counts.
#[utoipa::path(get, path = "/api/v1/metrics", tag = "system",
    responses((status = 200, description = "Process metrics", body = Envelope<Metrics>)))]
pub async fn metrics(State(state): State<AppState>) -> Ok200<Metrics> {
    let active = state.active();
    let (p50, p99, steps, events, eps) = active.as_ref().map_or((0.0, 0.0, 0, 0, 0.0), |a| {
        let (p50, p99) = a.stats.percentiles_ms();
        (
            p50,
            p99,
            a.stats.steps.load(Ordering::Relaxed),
            a.stats.events.load(Ordering::Relaxed),
            a.stats.events_per_sec(),
        )
    });
    let c = state.store().counters();
    let sent = c.sent.load(Ordering::Relaxed);
    let committed = c.committed.load(Ordering::Relaxed);
    ok(
        Metrics {
            step_ms_p50: p50,
            step_ms_p99: p99,
            steps,
            events,
            events_per_sec: eps,
            queue_depth: state.store().queue_depth(),
            store_lag_events: sent.saturating_sub(committed),
            clients: state.0.hub_counters.clients.load(Ordering::Relaxed),
            clients_dropped: state.0.hub_counters.dropped.load(Ordering::Relaxed),
            backtests_running: state.0.backtests.running(),
            stages: crate::stage_times::global().table(),
        },
        Meta::system(),
    )
}

/// The configuration a new run starts from.
#[utoipa::path(get, path = "/api/v1/config/defaults", tag = "system",
    responses((status = 200, description = "Default configuration sections", body = Envelope<ConfigDefaults>)))]
pub async fn config_defaults(State(state): State<AppState>) -> Ok200<ConfigDefaults> {
    ok(state.0.defaults.view(), Meta::system())
}

/// Every key a `set` override may name (`POST /backtests` `set` and `sweep`, `artha backtest
/// --set`), with its default value: dotted paths into the run configuration as it serialises.
#[utoipa::path(get, path = "/api/v1/config/keys", tag = "system",
    responses((status = 200, description = "Settable keys and their defaults", body = Envelope<Vec<ConfigKey>>),
              (status = "default", description = "Error", body = ErrorBody)))]
pub async fn config_keys(State(state): State<AppState>) -> crate::error::ApiResult<Ok200<Vec<ConfigKey>>> {
    let d = crate::cases::runner::case_defaults(&state.0.defaults);
    let cfg = d.config(
        artha_core::ids::RunId::from_u64(0),
        RunMode::Backtest,
        0,
        1,
        None,
        None,
        None,
        &crate::state::RunOverrides::default(),
    )?;
    let keys = crate::methods::settable_keys(&cfg);
    let root = serde_json::to_value(&cfg).map_err(|e| crate::error::ApiError::internal(e.to_string()))?;
    let items: Vec<ConfigKey> = keys
        .into_iter()
        .map(|k| {
            let value = crate::methods::default_of(&root, &k);
            ConfigKey { key: k, value }
        })
        .collect();
    // The whole list in one answer; `meta.total` says so, as on every other list (04 §1).
    let total = items.len() as u64;
    Ok(ok(items, Meta::system().total(total)))
}

/// One settable key.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct ConfigKey {
    /// Dotted key.
    pub key: String,
    /// Its value in the server's defaults (no preset applied).
    pub value: serde_json::Value,
}

/// The OpenAPI document (not wrapped in an envelope).
#[utoipa::path(get, path = "/api/v1/openapi.json", tag = "system",
    responses((status = 200, description = "The OpenAPI document", body = Object),
              (status = "default", description = "Error", body = ErrorBody)))]
pub async fn openapi_json() -> impl IntoResponse {
    (
        [(axum::http::header::CONTENT_TYPE, "application/json")],
        crate::openapi::document(),
    )
}
