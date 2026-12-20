//! `siddhi-features` — streaming indicators, bar aggregation and feature assembly (docs/06 §1–5).
//!
//! Kind: pure. See `docs/02-architecture.md` §2 for where this crate sits in the dependency rule.
//! Every indicator is a streaming state machine ([`Indicator`]); batch evaluation folds the stream.
//! [`SymbolState`] assembles a symbol's `FeatureSet` from completed bars only.
#![cfg_attr(
    test,
    allow(
        clippy::float_cmp,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::many_single_char_names,
        clippy::type_complexity,
        clippy::manual_midpoint
    )
)]

pub mod aggregator;
pub mod config;
pub mod indicator;
pub mod ma;
pub mod osc;
pub mod range;
pub mod ring;
pub mod series;
pub mod session;
pub mod state;
pub mod stats;
pub mod vol;

pub use aggregator::{Aggregator, Emitted};
pub use config::FeatureConfig;
pub use indicator::{Indicator, batch};
pub use ma::{Ema, Sma, Wilder};
pub use osc::{Adx, AdxOut, EfficiencyRatio, Macd, MacdOut, Rsi};
pub use range::{
    Atr, Bollinger, BollingerOut, Donchian, DonchianOut, Keltner, KeltnerOut, Squeeze, TrueRange,
};
pub use series::{IndicatorSeries, IndicatorSet, NamedSeries};
pub use session::{OpeningRange, PivotOut, Pivots, RvolTod, SessionVwap};
pub use state::SymbolState;
pub use stats::{RobustZ, RollingMedian, RollingMinMax, RollingStd, ZScore};
pub use vol::{
    EwmaVar, HvCloseClose, HvGarmanKlass, HvParkinson, HvRogersSatchell, HvYangZhang, RealizedVar,
};

#[cfg(test)]
mod naive;
#[cfg(test)]
mod tests_indicators;
#[cfg(test)]
mod tests_props;
#[cfg(test)]
mod tests_state;
#[cfg(test)]
mod testutil;
