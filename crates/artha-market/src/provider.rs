//! The market provider trait and the data it hands to the engine (docs/05 §9).

use artha_core::events::InputEvent;
use artha_core::market::{Bar, Universe};
use artha_core::time::TradingDay;
use artha_core::truth::TruthSession;

/// A source of market sessions: the synthetic market in Phase 1, recorded or live data later.
pub trait MarketProvider {
    /// The run's symbols.
    fn universe(&self) -> &Universe;
    /// History before the first trading session. Generated once: call it before the first
    /// `next_session`; a later call returns empty vectors (only `first_day` is set).
    fn warmup(&mut self) -> WarmupData;
    /// The next trading session: its input events in kernel order, and its truth (kept by the shell).
    fn next_session(&mut self) -> Option<SessionData>;
}

/// A receiver of streamed warm-up sessions: one call per session with `rows[i]`, symbol `i`'s
/// minute bars (see `SyntheticMarket::warmup_streamed`).
pub type WarmupSink<'a> = dyn FnMut(&[Vec<Bar>]) + 'a;

/// History delivered before the first trading session.
#[derive(Debug, Clone, PartialEq)]
pub struct WarmupData {
    /// Per symbol, the regular-session daily bar of every warm-up session (oldest first).
    pub daily: Vec<Vec<Bar>>,
    /// Per symbol, realised variance of one-minute log returns per warm-up session.
    pub daily_rv: Vec<Vec<f64>>,
    /// Per symbol, the minute bars (pre-market and regular) of the last `intraday_history_days` sessions.
    pub minute: Vec<Vec<Vec<Bar>>>,
    /// `regime_history_days` sessions of benchmark daily bar and realised variance (oldest first).
    pub benchmark_history: Vec<(Bar, f64)>,
    /// The first trading session after the warm-up.
    pub first_day: TradingDay,
}

/// One trading session.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionData {
    /// The session's day.
    pub day: TradingDay,
    /// Input events sorted by `InputEvent::order_key`.
    pub events: Vec<InputEvent>,
    /// Hidden labels of the session; never passed to the kernel.
    pub truth: TruthSession,
}
