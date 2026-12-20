//! Configuration types referenced by `RunConfig`, each with a `Default` matching `config/*.toml`
//! (docs/03 §11, docs/02 §9).

pub mod app;
pub mod market;
pub mod policy;
pub mod screener;
pub mod siddhi;
pub mod strategies;

pub use app::{ArthaConfig, LogConfig, ServerConfig};
pub use market::{
    FutureSplice, HARD_DRIFT_SCALE, MARKET_MODEL_VERSION, MarketConfig, MarketPreset, Script, market_label,
};
pub use policy::{BucketWindow, Policy};
pub use screener::{ScoreWeights, ScreenerConfig};
pub use siddhi::SiddhiConfig;
pub use strategies::{StrategiesConfig, StrategyConfig};

#[cfg(test)]
mod tests;
