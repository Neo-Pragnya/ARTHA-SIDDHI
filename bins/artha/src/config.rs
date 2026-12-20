//! Layered configuration (docs/02 §9): built-in defaults, then `config/*.toml`, then environment
//! overrides `ARTHA__SECTION__KEY` (`ARTHA__SERVER__BIND`, `ARTHA__MARKET__UNIVERSE_SIZE`, …).

use anyhow::{Context, Result};
use artha_api::RunDefaults;
use artha_core::config::app::ArthaConfig;
use figment::Figment;
use figment::providers::{Env, Format, Serialized, Toml};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::path::Path;

/// Top-level keys of `artha.toml`.
const APP_KEYS: [&str; 4] = ["version", "server", "data_dir", "log"];

/// Everything loaded from the configuration directory.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// `artha.toml`.
    pub app: ArthaConfig,
    /// The run sections.
    pub defaults: RunDefaults,
}

/// One section: defaults, then `<dir>/<file>` if present, then `ARTHA__<SECTION>__…`.
fn section<T: Serialize + DeserializeOwned + Default>(
    dir: &Path,
    file: &str,
    env_section: &str,
) -> Result<T> {
    let prefix = format!("ARTHA__{}__", env_section.to_ascii_uppercase());
    Figment::from(Serialized::defaults(T::default()))
        .merge(Toml::file(dir.join(file)))
        .merge(Env::prefixed(&prefix).split("__"))
        .extract()
        .with_context(|| format!("reading {}", dir.join(file).display()))
}

/// Loads `artha.toml` and the run sections from `dir` (missing files keep the built-in defaults).
pub fn load(dir: &Path) -> Result<Loaded> {
    let app: ArthaConfig = Figment::from(Serialized::defaults(ArthaConfig::default()))
        .merge(Toml::file(dir.join("artha.toml")))
        .merge(
            Env::prefixed("ARTHA__")
                .filter(|k| {
                    let k = k.as_str().to_ascii_lowercase();
                    APP_KEYS
                        .iter()
                        .any(|top| k == *top || k.starts_with(&format!("{top}__")))
                })
                .split("__"),
        )
        .extract()
        .with_context(|| format!("reading {}", dir.join("artha.toml").display()))?;
    let defaults = RunDefaults {
        market: section(dir, "market.toml", "market")?,
        policy: section(dir, "policy.toml", "policy")?,
        strategies: section(dir, "strategies.toml", "strategies")?,
        siddhi: section(dir, "siddhi.toml", "siddhi")?,
        screener: section(dir, "screener.toml", "screener")?,
        preset: None,
        market_preset: None,
    };
    Ok(Loaded { app, defaults })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repository_config_equals_defaults_where_documented() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config");
        let l = load(&dir).unwrap();
        assert_eq!(l.app.server.bind, "127.0.0.1:8787");
        assert!(!l.app.server.allow_remote);
        assert_eq!(l.defaults.market.universe_size, 200);
        assert_eq!(l.defaults.screener, artha_core::config::ScreenerConfig::default());
    }

    #[test]
    fn missing_directory_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let l = load(dir.path()).unwrap();
        assert_eq!(l.app, ArthaConfig::default());
        assert_eq!(l.defaults, RunDefaults::default());
    }
}
