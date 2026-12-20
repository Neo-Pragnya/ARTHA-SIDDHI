//! Runs: environment, mode, status, `RunConfig` and its hash, `RunInfo` (docs/03 §9).

use crate::config::{
    MARKET_MODEL_VERSION, MarketConfig, Policy, ScreenerConfig, SiddhiConfig, StrategiesConfig,
};
use crate::error::CoreError;
use crate::ids::RunId;
use crate::money::Money;
use crate::time::{TradingDay, Ts};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Where orders go; the engine refuses `Live`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Environment {
    /// Headless simulation.
    Backtest,
    /// Interactive paper trading against the simulator.
    Paper,
    /// Real money. Refused in this code base.
    Live,
}

impl Environment {
    /// `Err(EnvironmentRefused)` for `Live`, `Ok(())` otherwise.
    pub fn ensure_allowed(self) -> Result<(), CoreError> {
        match self {
            Self::Live => Err(CoreError::EnvironmentRefused),
            Self::Backtest | Self::Paper => Ok(()),
        }
    }
}

/// Kind of run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    /// Interactive, paced.
    Paper,
    /// Headless, unpaced.
    Backtest,
}

/// Life-cycle state of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    /// Created, not started.
    Created,
    /// Running.
    Running,
    /// Paused.
    Paused,
    /// Finished all sessions.
    Completed,
    /// Stopped by the kill switch or a broken invariant.
    Halted,
    /// The process stopped during the run.
    Interrupted,
    /// Failed with an error.
    Failed,
}

/// Everything that determines a run's output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RunConfig {
    /// Run id (assigned by the shell).
    pub id: RunId,
    /// Mode.
    pub mode: RunMode,
    /// Environment.
    pub env: Environment,
    /// Master seed.
    pub seed: u64,
    /// Synthetic market configuration (docs/05).
    pub market: MarketConfig,
    /// Policy (docs/09).
    pub policy: Policy,
    /// Strategies (docs/08).
    pub strategies: StrategiesConfig,
    /// Inference configuration (docs/07).
    pub siddhi: SiddhiConfig,
    /// Screener configuration (docs/06 §6).
    pub screener: ScreenerConfig,
    /// First reported trading day (after warm-up and burn-in).
    pub start_day: TradingDay,
    /// Reported trading sessions, from `start_day`.
    pub sessions: u32,
    /// Burn-in sessions stepped before `start_day` to fit the calibration maps (docs/11 §8);
    /// they trade nothing and are not reported. 0 turns burn-in off.
    #[serde(default = "default_burn_in")]
    pub burn_in_sessions: u32,
    /// Opening deposit.
    pub starting_cash: Money,
    /// Hex SHA-256 of the canonical JSON of everything except `id`, `label` and `config_hash`
    /// (plus the market model version); see [`RunConfig::compute_hash`].
    pub config_hash: String,
    /// Optional label.
    pub label: Option<String>,
}

/// Default number of burn-in sessions.
pub const DEFAULT_BURN_IN_SESSIONS: u32 = 20;

fn default_burn_in() -> u32 {
    DEFAULT_BURN_IN_SESSIONS
}

/// A named set of configuration changes applied over the defaults before any override.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    /// Exercises orders, fills, the ledger and settlement whatever calibration concludes:
    /// `strategies.min_edge_r = -1`, `policy.kelly_enabled = false`, `policy.risk_per_trade = 0.0025`.
    /// The label is prefixed `exercise: `; results carry [`crate::eval::EXERCISE_NOTICE`].
    Exercise,
}

impl Preset {
    /// The wire name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Exercise => "exercise",
        }
    }

    /// Parses a wire name.
    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "exercise" => Ok(Self::Exercise),
            _ => Err(CoreError::InvalidConfig(format!(
                "unknown preset {s} (known: exercise)"
            ))),
        }
    }

    /// Applies the preset to the strategy and policy sections, and nothing else.
    pub fn apply(self, strategies: &mut StrategiesConfig, policy: &mut Policy) {
        match self {
            Self::Exercise => {
                strategies.min_edge_r = -1.0;
                policy.kelly_enabled = false;
                policy.risk_per_trade = 0.0025;
            }
        }
    }

    /// The run label under the preset: `exercise: <label>` (or `exercise:` alone).
    pub fn label(self, label: Option<&str>) -> String {
        format!("{}: {}", self.as_str(), label.unwrap_or(""))
            .trim_end()
            .to_owned()
    }
}

/// Top-level keys excluded from [`RunConfig::compute_hash`].
pub const HASH_EXCLUDED_KEYS: [&str; 3] = ["id", "label", "config_hash"];

impl RunConfig {
    /// Hex SHA-256 over canonical JSON (keys sorted, no whitespace) of every field except
    /// `id`, `label` and `config_hash`, plus `market_model_version` = [`MARKET_MODEL_VERSION`].
    pub fn compute_hash(&self) -> Result<String, CoreError> {
        let mut value = serde_json::to_value(self).map_err(|e| CoreError::Internal(e.to_string()))?;
        if let serde_json::Value::Object(map) = &mut value {
            for k in HASH_EXCLUDED_KEYS {
                map.remove(k);
            }
            map.insert(
                "market_model_version".into(),
                serde_json::Value::from(MARKET_MODEL_VERSION),
            );
        }
        let canonical = canonical_json(&value);
        Ok(hex::encode(Sha256::digest(canonical.as_bytes())))
    }

    /// True for a run that exercises the machinery rather than tests a strategy: its edge floor
    /// is negative (the `exercise` preset sets −1). Its results carry [`crate::eval::EXERCISE_NOTICE`].
    pub fn is_exercise(&self) -> bool {
        self.strategies.min_edge_r < 0.0
    }

    /// True for a run on the null market (`market.drift_scale == 0`, ADR 017). Its results carry
    /// [`crate::eval::NULL_MARKET_NOTICE`].
    pub fn is_null_market(&self) -> bool {
        self.market.drift_scale == 0.0
    }

    /// Sets `config_hash` to [`RunConfig::compute_hash`] and returns the config.
    pub fn with_hash(mut self) -> Result<Self, CoreError> {
        self.config_hash = self.compute_hash()?;
        Ok(self)
    }
}

/// Canonical JSON text: object keys sorted by byte order, no whitespace, numbers as serde_json prints them.
pub fn canonical_json(v: &serde_json::Value) -> String {
    let mut out = String::new();
    write_canonical(v, &mut out);
    out
}

fn write_canonical(v: &serde_json::Value, out: &mut String) {
    use serde_json::Value;
    match v {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String((*k).clone()).to_string());
                out.push(':');
                if let Some(child) = map.get(*k) {
                    write_canonical(child, out);
                }
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(item, out);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// A stored run and its progress.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RunInfo {
    /// Configuration.
    pub config: RunConfig,
    /// Status.
    pub status: RunStatus,
    /// Wall-clock creation time (RFC 3339), set by the shell.
    pub created_wall: String,
    /// Virtual clock, once started.
    pub clock: Option<Ts>,
    /// Sessions completed.
    pub sessions_done: u32,
    /// Last output event sequence number.
    pub last_seq: u64,
    /// What the burn-in sessions produced, once the first reported step has run (docs/11 §8).
    #[serde(default)]
    pub burn_in: Option<crate::events::BurnInSummary>,
    /// True once a paper run's hidden labels were revealed before the clock passed their day (docs/04 §8).
    /// Stored, so the mark survives a restart.
    #[serde(default)]
    pub truth_revealed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples;

    #[test]
    fn the_exercise_preset_sets_three_values_and_the_label() {
        let mut c = samples::run_config();
        assert!(!c.is_exercise());
        let before = c.clone();
        Preset::Exercise.apply(&mut c.strategies, &mut c.policy);
        assert!(c.is_exercise());
        assert_eq!(c.strategies.min_edge_r, -1.0);
        assert!(!c.policy.kelly_enabled);
        assert_eq!(c.policy.risk_per_trade, 0.0025);
        let mut back = c.clone();
        back.strategies.min_edge_r = before.strategies.min_edge_r;
        back.policy.kelly_enabled = before.policy.kelly_enabled;
        back.policy.risk_per_trade = before.policy.risk_per_trade;
        assert_eq!(back, before, "the preset changed something else");
        assert_eq!(Preset::Exercise.label(Some("smoke")), "exercise: smoke");
        assert_eq!(Preset::Exercise.label(None), "exercise:");
        assert_eq!(Preset::parse("exercise").unwrap(), Preset::Exercise);
        assert!(Preset::parse("fast").is_err());
        assert_eq!(serde_json::to_string(&Preset::Exercise).unwrap(), "\"exercise\"");
        assert!(crate::eval::notice(true).ends_with(crate::eval::EXERCISE_NOTICE));
        assert_eq!(crate::eval::notice(false), crate::eval::SYNTHETIC_NOTICE);
        let both = crate::eval::notice_for(true, true);
        assert!(both.starts_with(crate::eval::SYNTHETIC_NOTICE));
        assert!(both.contains(crate::eval::NULL_MARKET_NOTICE));
        assert!(both.ends_with(crate::eval::EXERCISE_NOTICE));
        let mut c = crate::samples::run_config();
        assert!(!c.is_null_market());
        crate::config::MarketPreset::Null.apply(&mut c.market);
        assert!(c.is_null_market());
        assert_eq!(
            crate::config::market_label(0.0, Some("x".into())).as_deref(),
            Some("null market: x")
        );
        assert_eq!(crate::config::market_label(0.35, None), None);
    }

    #[test]
    fn live_is_refused() {
        assert_eq!(
            Environment::Live.ensure_allowed(),
            Err(CoreError::EnvironmentRefused)
        );
        assert!(Environment::Paper.ensure_allowed().is_ok());
    }

    #[test]
    fn hash_ignores_id_label_and_hash() {
        let base = samples::run_config();
        let hash = base.compute_hash().unwrap();
        assert_eq!(hash.len(), 64);
        assert_eq!(base.config_hash, hash);
        let mut relabelled = base.clone();
        relabelled.id = RunId::new("run_other");
        relabelled.label = Some("x".into());
        relabelled.config_hash = "deadbeef".into();
        assert_eq!(relabelled.compute_hash().unwrap(), hash);
        let mut reseeded = base.clone();
        reseeded.seed += 1;
        assert_ne!(reseeded.compute_hash().unwrap(), hash);
        let mut richer = base;
        richer.starting_cash += Money(1);
        assert_ne!(richer.compute_hash().unwrap(), hash);
    }

    #[test]
    fn canonical_json_sorts_keys() {
        let v: serde_json::Value =
            serde_json::from_str(r#"{"b":1,"a":{"d":[1,{"z":0,"y":2}],"c":"x"}}"#).unwrap();
        assert_eq!(
            canonical_json(&v),
            r#"{"a":{"c":"x","d":[1,{"y":2,"z":0}]},"b":1}"#
        );
    }
}
