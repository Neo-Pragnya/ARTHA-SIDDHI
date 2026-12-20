//! Shared application state: options, run defaults, the store, the active run, the hub, backtests.

use crate::backtest::BacktestPool;
use crate::driver::ActiveRun;
use crate::dto::ConfigDefaults;
use crate::error::{ApiError, ApiResult};
use crate::hub::{self, HubCounters, HubSender};
use crate::regen::RegenCache;
use crate::store::{ReaderPool, StoreHandle};
use arc_swap::ArcSwapOption;
use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::config::{
    MarketConfig, MarketPreset, Policy, ScreenerConfig, SiddhiConfig, StrategiesConfig,
};
use artha_core::eval::TruthReport;
use artha_core::ids::RunId;
use artha_core::money::Money;
use artha_core::run::{
    DEFAULT_BURN_IN_SESSIONS, Environment, Preset, RunConfig, RunInfo, RunMode, RunStatus,
};
use artha_core::time::TradingDay;
use artha_store::{Page, RunFilter};
use parking_lot::Mutex;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Default first trading day of a run.
pub const DEFAULT_START_DAY: (i32, u32, u32) = (2025, 1, 2);
/// Default opening deposit, dollars.
pub const DEFAULT_STARTING_CASH: f64 = 100_000.0;

/// The configuration sections a new run starts from (`config/*.toml`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunDefaults {
    /// `market.toml`.
    pub market: MarketConfig,
    /// `policy.toml`.
    pub policy: Policy,
    /// `strategies.toml`.
    pub strategies: StrategiesConfig,
    /// `siddhi.toml`.
    pub siddhi: SiddhiConfig,
    /// `screener.toml`.
    pub screener: ScreenerConfig,
    /// Preset applied to every new run that does not name one (`artha serve --preset`).
    pub preset: Option<Preset>,
    /// Market preset applied to every new run that does not name one (`artha serve --market-preset`).
    pub market_preset: Option<MarketPreset>,
}

/// Overrides of one run, each merged over the defaults.
#[derive(Debug, Clone, Default)]
pub struct RunOverrides {
    /// Partial `MarketConfig`.
    pub market: Option<serde_json::Value>,
    /// Partial `Policy`.
    pub policy: Option<serde_json::Value>,
    /// Partial `StrategiesConfig`.
    pub strategies: Option<serde_json::Value>,
    /// Partial `SiddhiConfig`.
    pub siddhi: Option<serde_json::Value>,
    /// Partial `ScreenerConfig`.
    pub screener: Option<serde_json::Value>,
    /// Burn-in sessions (default [`DEFAULT_BURN_IN_SESSIONS`]).
    pub burn_in_sessions: Option<u32>,
    /// Preset applied over the defaults before the overrides (default: the server's).
    pub preset: Option<Preset>,
    /// Market preset (`standard`, `hard`, `null`) applied to the market section before its
    /// overrides (default: the server's).
    pub market_preset: Option<MarketPreset>,
    /// `--set` overrides by dotted key, applied after the presets and the section overrides, in
    /// order (see [`crate::methods`]).
    pub sets: Vec<crate::methods::Set>,
}

impl RunDefaults {
    /// The defaults as the API shows them.
    pub fn view(&self) -> ConfigDefaults {
        ConfigDefaults {
            market: self.market.clone(),
            policy: self.policy.clone(),
            strategies: self.strategies.clone(),
            siddhi: self.siddhi.clone(),
            screener: self.screener.clone(),
            burn_in_sessions: artha_core::run::DEFAULT_BURN_IN_SESSIONS,
            preset: self.preset,
            market_preset: self.market_preset,
        }
    }

    /// A run configuration: defaults with `o` merged over them, hashed. Invalid sections are `unprocessable`.
    #[allow(clippy::too_many_arguments)]
    pub fn config(
        &self,
        id: RunId,
        mode: RunMode,
        seed: u64,
        sessions: u32,
        start_day: Option<TradingDay>,
        starting_cash: Option<Money>,
        label: Option<String>,
        o: &RunOverrides,
    ) -> ApiResult<RunConfig> {
        let top = |k: &str| o.sets.iter().rev().find(|(key, _)| key == k).map(|(_, v)| v);
        let all_keys = if o.sets.is_empty() {
            Vec::new()
        } else {
            let mut plain = o.clone();
            plain.sets.clear();
            let base = self.config(
                id.clone(),
                mode,
                seed,
                sessions.max(1),
                start_day,
                starting_cash,
                None,
                &plain,
            )?;
            let keys = crate::methods::settable_keys(&base);
            for (k, _) in &o.sets {
                crate::methods::check_head(k, &keys)?;
            }
            keys
        };
        let field = |k: &str| top(k).cloned();
        let sessions = match field("sessions") {
            Some(v) => serde_json::from_value(v)
                .map_err(|e| ApiError::unprocessable(format!("--set sessions: {e}")))?,
            None => sessions,
        };
        let start_day = match field("start_day") {
            Some(v) => Some(
                serde_json::from_value(v)
                    .map_err(|e| ApiError::unprocessable(format!("--set start_day: {e}")))?,
            ),
            None => start_day,
        };
        let starting_cash = match field("starting_cash") {
            Some(v) => Some(
                serde_json::from_value(v)
                    .map_err(|e| ApiError::unprocessable(format!("--set starting_cash: {e}")))?,
            ),
            None => starting_cash,
        };
        let burn_in = match field("burn_in_sessions") {
            Some(v) => Some(
                serde_json::from_value(v)
                    .map_err(|e| ApiError::unprocessable(format!("--set burn_in_sessions: {e}")))?,
            ),
            None => o.burn_in_sessions,
        };
        if sessions == 0 {
            return Err(ApiError::unprocessable("sessions must be at least 1"));
        }
        let start_day = start_day.unwrap_or_else(default_start_day);
        let cal = UsEquityCalendar;
        if !(artha_core::calendar::TABLE_FIRST_YEAR..=artha_core::calendar::TABLE_LAST_YEAR)
            .contains(&chrono::Datelike::year(&start_day.date()))
        {
            return Err(ApiError::unprocessable(
                "start_day is outside the calendar table (2024–2027)",
            ));
        }
        let start_day = if cal.is_trading_day(start_day) {
            start_day
        } else {
            cal.next_trading_day(start_day)
        };
        let starting_cash = starting_cash.unwrap_or_else(|| Money::from_dollars(DEFAULT_STARTING_CASH));
        if starting_cash.0 <= 0 {
            return Err(ApiError::unprocessable("starting_cash must be positive"));
        }
        let (mut strategies, mut policy) = (self.strategies.clone(), self.policy.clone());
        let preset = o.preset.or(self.preset);
        let label = match preset {
            Some(p) => {
                p.apply(&mut strategies, &mut policy);
                Some(p.label(label.as_deref()))
            }
            None => label,
        };
        let mut market = self.market.clone();
        if let Some(mp) = o.market_preset.or(self.market_preset) {
            mp.apply(&mut market);
        }
        let market: MarketConfig = section(&market, o.market.as_ref(), "market", &o.sets, &all_keys)?;
        if !(0.0..=2.0).contains(&market.drift_scale) {
            return Err(ApiError::unprocessable(format!(
                "market.drift_scale {} outside [0, 2]",
                market.drift_scale
            )));
        }
        let label = artha_core::config::market_label(market.drift_scale, label);
        let cfg = RunConfig {
            id,
            mode,
            env: match mode {
                RunMode::Paper => Environment::Paper,
                RunMode::Backtest => Environment::Backtest,
            },
            seed,
            market,
            policy: section(&policy, o.policy.as_ref(), "policy", &o.sets, &all_keys)?,
            strategies: section(
                &strategies,
                o.strategies.as_ref(),
                "strategies",
                &o.sets,
                &all_keys,
            )?,
            siddhi: section(&self.siddhi, o.siddhi.as_ref(), "siddhi", &o.sets, &all_keys)?,
            screener: section(
                &self.screener,
                o.screener.as_ref(),
                "screener",
                &o.sets,
                &all_keys,
            )?,
            start_day,
            sessions,
            burn_in_sessions: burn_in.unwrap_or(DEFAULT_BURN_IN_SESSIONS),
            starting_cash,
            config_hash: String::new(),
            label,
        };
        Ok(cfg.with_hash()?)
    }
}

/// The default first trading day.
pub fn default_start_day() -> TradingDay {
    let (y, m, d) = DEFAULT_START_DAY;
    TradingDay::from_ymd(y, m, d)
        .unwrap_or_else(|| UsEquityCalendar.trading_day_of(artha_core::time::Ts::EPOCH))
}

/// A section: `base` with `patch` merged over it, then the sets that address it applied.
fn section<T: Serialize + DeserializeOwned>(
    base: &T,
    patch: Option<&serde_json::Value>,
    name: &str,
    sets: &[crate::methods::Set],
    all: &[String],
) -> ApiResult<T> {
    let mine: Vec<&crate::methods::Set> = sets
        .iter()
        .filter(|(k, _)| crate::methods::head(k).0 == name)
        .collect();
    let merged: T = merge(base, patch, name)?;
    if mine.is_empty() {
        return Ok(merged);
    }
    let mut v = serde_json::to_value(&merged).map_err(|e| ApiError::internal(e.to_string()))?;
    crate::methods::apply_to_section(&mut v, name, &mine, all)?;
    serde_json::from_value(v).map_err(|e| ApiError::unprocessable(format!("--set {name}: {e}")))
}

/// `base` with the JSON object `patch` merged over it (objects recursively, everything else replaced).
pub fn merge<T: Serialize + DeserializeOwned>(
    base: &T,
    patch: Option<&serde_json::Value>,
    name: &str,
) -> ApiResult<T> {
    let Some(patch) = patch else {
        return serde_json::from_value(
            serde_json::to_value(base).map_err(|e| ApiError::internal(e.to_string()))?,
        )
        .map_err(|e| ApiError::internal(e.to_string()));
    };
    if !patch.is_object() {
        return Err(ApiError::unprocessable(format!("{name} must be an object")));
    }
    let mut v = serde_json::to_value(base).map_err(|e| ApiError::internal(e.to_string()))?;
    merge_value(&mut v, patch);
    serde_json::from_value(v).map_err(|e| ApiError::unprocessable(format!("{name}: {e}")))
}

fn merge_value(dst: &mut serde_json::Value, patch: &serde_json::Value) {
    match (dst, patch) {
        (serde_json::Value::Object(d), serde_json::Value::Object(p)) => {
            for (k, v) in p {
                match d.get_mut(k) {
                    Some(slot) => merge_value(slot, v),
                    None => {
                        d.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (d, p) => *d = p.clone(),
    }
}

/// Process options of the server.
#[derive(Debug, Clone)]
pub struct ServerOptions {
    /// Data directory (database, run artefacts, logs).
    pub data_dir: PathBuf,
    /// Build version.
    pub version: String,
    /// Frames a WebSocket client may have queued before it is dropped.
    pub ws_client_queue: usize,
    /// Heartbeat interval of the WebSocket, seconds.
    pub heartbeat_secs: u64,
    /// Threads of the backtest worker pool.
    pub backtest_workers: usize,
    /// Access token required on every request (only when remote binding is allowed).
    pub access_token: Option<String>,
    /// The case library (`<dir>/<group>/<name>.toml`; `artha --cases`, default `cases`).
    pub cases_dir: PathBuf,
}

impl ServerOptions {
    /// Options with defaults for `data_dir`.
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            ws_client_queue: 1024,
            heartbeat_secs: 15,
            backtest_workers: std::thread::available_parallelism()
                .map_or(2, |n| n.get().saturating_sub(1).max(1)),
            access_token: None,
            cases_dir: PathBuf::from("cases"),
        }
    }

    /// The SQLite database.
    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("artha.db")
    }
}

/// State shared by every handler. Cheap to clone.
#[derive(Clone)]
pub struct AppState(pub(crate) Arc<Inner>);

pub(crate) struct Inner {
    pub opts: ServerOptions,
    pub defaults: RunDefaults,
    pub store: StoreHandle,
    pub readers: ReaderPool,
    pub active: Arc<ArcSwapOption<ActiveRun>>,
    pub hub: HubSender,
    pub hub_counters: Arc<HubCounters>,
    pub backtests: BacktestPool,
    pub regen: RegenCache,
    pub truth_reports: Mutex<BTreeMap<RunId, Arc<TruthReport>>>,
    pub run_seq: AtomicU64,
    pub client_seq: AtomicU64,
    pub create_lock: tokio::sync::Mutex<()>,
    /// The last result of each case run through the API in this process.
    pub case_results: Mutex<BTreeMap<String, crate::cases::runner::CaseResult>>,
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState")
            .field("data_dir", &self.0.opts.data_dir)
            .finish_non_exhaustive()
    }
}

impl AppState {
    /// Opens the store, marks runs left running by a previous process as `interrupted`, and starts
    /// the hub (call inside a tokio runtime).
    pub fn new(opts: ServerOptions, defaults: RunDefaults) -> ApiResult<Self> {
        std::fs::create_dir_all(&opts.data_dir)
            .map_err(|e| ApiError::internal(format!("data directory: {e}")))?;
        let store = StoreHandle::open(opts.db_path())?;
        let readers = ReaderPool::new(opts.db_path());
        let stale = readers.read_blocking(|r| {
            let mut out = Vec::new();
            for status in [RunStatus::Created, RunStatus::Running, RunStatus::Paused] {
                let filter = RunFilter {
                    mode: None,
                    status: Some(status),
                };
                out.extend(r.runs(&filter, &Page::first(artha_store::MAX_LIMIT))?.items);
            }
            Ok(out)
        })?;
        if !stale.is_empty() {
            let s = store.clone();
            tokio::spawn(async move {
                for info in stale {
                    let id = info.config.id.clone();
                    let _ = s
                        .call(move |w| w.set_run_status(&id, RunStatus::Interrupted))
                        .await;
                }
            });
        }
        let active = Arc::new(ArcSwapOption::empty());
        let hub_counters = Arc::new(HubCounters::default());
        let hub = hub::spawn(Arc::clone(&active), Arc::clone(&hub_counters));
        let backtests = BacktestPool::new(opts.backtest_workers);
        Ok(Self(Arc::new(Inner {
            opts,
            defaults,
            store,
            readers,
            active,
            hub,
            hub_counters,
            backtests,
            regen: RegenCache::default(),
            truth_reports: Mutex::new(BTreeMap::new()),
            run_seq: AtomicU64::new(0),
            client_seq: AtomicU64::new(1),
            case_results: Mutex::new(BTreeMap::new()),
            create_lock: tokio::sync::Mutex::new(()),
        })))
    }

    /// Server options.
    pub fn options(&self) -> &ServerOptions {
        &self.0.opts
    }

    /// The active paper run, if any.
    pub fn active(&self) -> Option<Arc<ActiveRun>> {
        self.0.active.load_full()
    }

    /// The store writer.
    pub fn store(&self) -> &StoreHandle {
        &self.0.store
    }

    /// Test hook: advance a WebSocket channel's sequence number without sending (forces a gap).
    pub fn force_gap(&self, channel: &str) {
        let _ = self.0.hub.send(hub::HubMsg::ForceGap {
            channel: channel.to_owned(),
        });
    }

    /// A fresh run id: `run_` + 12 base32 digits of the wall-clock milliseconds and a counter.
    pub fn next_run_id(&self) -> RunId {
        let n = self.0.run_seq.fetch_add(1, Ordering::Relaxed);
        let ms = u64::try_from(crate::envelope::wall_now().0).unwrap_or(0);
        RunId::from_u64((ms << 8) | (n & 0xff))
    }
}

/// `RunInfo` of a new run.
pub fn new_run_info(config: RunConfig, status: RunStatus) -> RunInfo {
    RunInfo {
        config,
        status,
        created_wall: crate::envelope::wall_now_rfc3339(),
        clock: None,
        sessions_done: 0,
        last_seq: 0,
        burn_in: None,
        truth_revealed: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(defaults: &RunDefaults, o: &RunOverrides, label: Option<&str>) -> RunConfig {
        defaults
            .config(
                RunId::from_u64(1),
                RunMode::Backtest,
                7,
                2,
                None,
                None,
                label.map(str::to_owned),
                o,
            )
            .unwrap()
    }

    #[test]
    fn presets_and_burn_in_reach_the_run_configuration() {
        let d = RunDefaults::default();
        let plain = make(&d, &RunOverrides::default(), Some("a"));
        assert_eq!(plain.burn_in_sessions, DEFAULT_BURN_IN_SESSIONS);
        assert!(!plain.is_exercise());
        assert_eq!(plain.label.as_deref(), Some("a"));
        let o = RunOverrides {
            preset: Some(Preset::Exercise),
            burn_in_sessions: Some(0),
            ..RunOverrides::default()
        };
        let ex = make(&d, &o, Some("a"));
        assert!(ex.is_exercise());
        assert_eq!(ex.burn_in_sessions, 0);
        assert!(!ex.policy.kelly_enabled);
        assert_eq!(ex.policy.risk_per_trade, 0.0025);
        assert_eq!(ex.label.as_deref(), Some("exercise: a"));
        assert_ne!(ex.config_hash, plain.config_hash);
        // The server's preset applies when the request names none; overrides still win.
        let served = RunDefaults {
            preset: Some(Preset::Exercise),
            ..RunDefaults::default()
        };
        let o = RunOverrides {
            policy: Some(serde_json::json!({ "risk_per_trade": 0.001 })),
            ..RunOverrides::default()
        };
        let c = make(&served, &o, None);
        assert!(c.is_exercise());
        assert_eq!(c.policy.risk_per_trade, 0.001);
        assert_eq!(c.label.as_deref(), Some("exercise:"));
    }

    #[test]
    fn market_presets_set_the_drift_scale_and_label_the_null_market() {
        let d = RunDefaults::default();
        let with = |mp: MarketPreset, market: Option<serde_json::Value>| RunOverrides {
            market_preset: Some(mp),
            market,
            ..RunOverrides::default()
        };
        let std_c = make(&d, &with(MarketPreset::Standard, None), Some("a"));
        assert_eq!(std_c.market.drift_scale, 1.0);
        assert_eq!(std_c.label.as_deref(), Some("a"));
        let hard = make(&d, &with(MarketPreset::Hard, None), Some("a"));
        assert_eq!(hard.market.drift_scale, 0.35);
        assert_eq!(hard.label.as_deref(), Some("a"));
        assert_ne!(hard.config_hash, std_c.config_hash);
        let null = make(&d, &with(MarketPreset::Null, None), Some("a"));
        assert!(null.is_null_market());
        assert_eq!(null.label.as_deref(), Some("null market: a"));
        // With the exercise preset both prefixes appear, the market's outermost.
        let o = RunOverrides {
            preset: Some(Preset::Exercise),
            ..with(MarketPreset::Null, None)
        };
        assert_eq!(
            make(&d, &o, None).label.as_deref(),
            Some("null market: exercise:")
        );
        // A market override is merged after the preset; drift_scale 0 by override is the null market too.
        let o = with(
            MarketPreset::Null,
            Some(serde_json::json!({ "drift_scale": 0.5 })),
        );
        assert_eq!(make(&d, &o, None).market.drift_scale, 0.5);
        let o = RunOverrides {
            market: Some(serde_json::json!({ "drift_scale": 0.0 })),
            ..RunOverrides::default()
        };
        assert_eq!(make(&d, &o, None).label.as_deref(), Some("null market:"));
        // The server's market preset applies when the request names none.
        let served = RunDefaults {
            market_preset: Some(MarketPreset::Hard),
            ..RunDefaults::default()
        };
        assert_eq!(
            make(&served, &RunOverrides::default(), None).market.drift_scale,
            0.35
        );
        // Out of range is refused.
        let o = RunOverrides {
            market: Some(serde_json::json!({ "drift_scale": 2.5 })),
            ..RunOverrides::default()
        };
        let err = d
            .config(RunId::from_u64(1), RunMode::Backtest, 7, 2, None, None, None, &o)
            .unwrap_err();
        assert!(err.to_string().contains("drift_scale"), "{err}");
    }
}
