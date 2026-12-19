//! Server configuration (`config/artha.toml`, docs/02 §9 and §13). Not part of `RunConfig`.

use serde::{Deserialize, Serialize};

/// Process-level configuration: server, data directory, logging.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default, deny_unknown_fields)]
pub struct ArthaConfig {
    /// Version (1).
    pub version: u32,
    /// HTTP server.
    pub server: ServerConfig,
    /// Data directory (SQLite database, run artefacts, logs), relative to the working directory.
    pub data_dir: String,
    /// Logging.
    pub log: LogConfig,
}

impl Default for ArthaConfig {
    fn default() -> Self {
        Self {
            version: 1,
            server: ServerConfig::default(),
            data_dir: "data".into(),
            log: LogConfig::default(),
        }
    }
}

/// HTTP server settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default, deny_unknown_fields)]
pub struct ServerConfig {
    /// Bind address (127.0.0.1:8787).
    pub bind: String,
    /// Allow binding to a non-loopback address; requires `access_token` (false).
    pub allow_remote: bool,
    /// Access token required when `allow_remote` is true; empty means none configured.
    pub access_token: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind: "127.0.0.1:8787".into(),
            allow_remote: false,
            access_token: String::new(),
        }
    }
}

/// Logging settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default, deny_unknown_fields)]
pub struct LogConfig {
    /// `tracing` filter directive ("info").
    pub level: String,
    /// Write JSON logs to `<data_dir>/logs/` (true).
    pub json_file: bool,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            level: "info".into(),
            json_file: true,
        }
    }
}
