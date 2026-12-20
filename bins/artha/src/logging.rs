//! Structured logging (docs/02 §12): human-readable lines on standard error, and JSON lines in
//! `<data_dir>/logs/artha.log` when `log.json_file` is set.

use anyhow::{Context, Result};
use artha_core::config::app::LogConfig;
use std::path::Path;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer, fmt};

/// Installs the global subscriber. `RUST_LOG` overrides `log.level`.
pub fn init(cfg: &LogConfig, data_dir: &Path) -> Result<()> {
    let filter = || EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(&cfg.level));
    let stderr = fmt::layer()
        .with_writer(std::io::stderr)
        .with_target(false)
        .with_filter(filter());
    let json = if cfg.json_file {
        let dir = data_dir.join("logs");
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("artha.log"))
            .context("opening the log file")?;
        Some(
            fmt::layer()
                .json()
                .with_writer(std::sync::Mutex::new(file))
                .with_filter(filter()),
        )
    } else {
        None
    };
    tracing_subscriber::registry()
        .with(stderr)
        .with(json)
        .try_init()
        .ok();
    Ok(())
}
