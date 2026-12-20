//! Market data regenerated from a run's seed (docs/02 §8): bars are not stored, because a run's
//! market is a pure function of `(market configuration, seed)`. Stored runs get their bars here;
//! every run gets its catalysts and halts here. Results are cut at the run's clock by the caller.

use crate::error::{ApiError, ApiResult};
use artha_core::events::InputEvent;
use artha_core::ids::{RunId, SymbolId};
use artha_core::market::{Bar, CatalystItem, Halt, Universe};
use artha_core::run::RunConfig;
use artha_core::time::Timeframe;
use artha_market::MarketProvider;
use parking_lot::Mutex;
use siddhi_features::{Aggregator, Indicator};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Regenerated market data of one run, for its first `sessions` sessions plus warm-up history.
#[derive(Debug)]
pub struct RegenData {
    /// Sessions generated.
    pub sessions: u32,
    /// Universe.
    pub universe: Universe,
    /// Bars per symbol, per timeframe in `Timeframe::ALL` order, oldest first.
    pub bars: Vec<[Vec<Bar>; 4]>,
    /// Catalyst items, by time.
    pub catalysts: Vec<CatalystItem>,
    /// Halts, by start time (with their end once known).
    pub halts: Vec<Halt>,
}

impl RegenData {
    /// Bars of `s` in `tf`.
    pub fn bars(&self, s: SymbolId, tf: Timeframe) -> &[Bar] {
        let i = Timeframe::ALL.iter().position(|t| *t == tf).unwrap_or(0);
        self.bars.get(s.index()).map_or(&[], |b| b[i].as_slice())
    }

    /// Generates the warm-up history and the first `sessions` sessions of `cfg`'s market (blocking).
    pub fn generate(cfg: &RunConfig, sessions: u32) -> ApiResult<Self> {
        let mut c = cfg.clone();
        c.sessions = sessions.max(1);
        let mut market = artha_engine::market_for(&c)?;
        market.set_truth_enabled(false);
        let universe = market.universe().clone();
        let n = universe.len();
        let mut minute: Vec<Vec<Bar>> = vec![Vec::new(); n];
        let mut daily: Vec<Vec<Bar>> = vec![Vec::new(); n];
        let warm = market.warmup();
        for (i, days) in warm.minute.iter().enumerate().take(n) {
            for day in days {
                minute[i].extend(day.iter().copied().filter(Bar::is_valid));
            }
        }
        for (i, bars) in warm.daily.iter().enumerate().take(n) {
            daily[i].extend(bars.iter().copied());
        }
        let mut catalysts = Vec::new();
        let mut halts: BTreeMap<(u32, i64), Halt> = BTreeMap::new();
        // Burn-in sessions come first; their bars are history before the first reported session.
        let total = sessions + c.burn_in_sessions;
        let mut generated = 0;
        while generated < total {
            let Some(s) = market.next_session() else { break };
            generated += 1;
            for ev in s.events {
                match ev {
                    InputEvent::MinuteClose { bars, .. } => {
                        for (sym, b) in bars {
                            let v = &mut minute[sym.index()];
                            if b.is_valid() && v.last().is_none_or(|l| l.ts < b.ts) {
                                v.push(b);
                            }
                        }
                    }
                    InputEvent::Catalyst { item } => catalysts.push(item),
                    InputEvent::HaltChange { halt } => {
                        halts.insert((halt.symbol.0, halt.start.0), halt);
                    }
                    _ => {}
                }
            }
        }
        let first_session = warm.first_day;
        let bars = minute
            .into_iter()
            .zip(daily)
            .map(|(m, mut d)| {
                let m5 = aggregate(&m, Timeframe::M5);
                let m15 = aggregate(&m, Timeframe::M15);
                // Daily bars of the generated sessions (warm-up days come from the provider).
                let from = artha_core::calendar::et_instant(first_session, 0, 0);
                let fresh: Vec<Bar> = m.iter().copied().filter(|b| b.ts >= from).collect();
                d.extend(aggregate(&fresh, Timeframe::D1));
                [m, m5, m15, d]
            })
            .collect();
        Ok(Self {
            sessions: generated.saturating_sub(c.burn_in_sessions),
            universe,
            bars,
            catalysts,
            halts: halts.into_values().collect(),
        })
    }
}

/// Aggregates one-minute bars into `tf` bars (sessions never mix).
fn aggregate(minute: &[Bar], tf: Timeframe) -> Vec<Bar> {
    let mut agg = Aggregator::new(tf);
    let mut out = Vec::new();
    for b in minute {
        if let Some(e) = agg.update(b) {
            out.extend(e.iter());
        }
    }
    out.extend(agg.flush());
    out
}

/// A small cache of regenerated runs (the two most recently used).
#[derive(Debug, Default)]
pub struct RegenCache {
    entries: Mutex<Vec<(RunId, Arc<RegenData>)>>,
    universes: Mutex<BTreeMap<RunId, Arc<Universe>>>,
}

impl RegenCache {
    /// The universe of `cfg` (built without generating any session).
    pub async fn universe(&self, cfg: &RunConfig) -> ApiResult<Arc<Universe>> {
        if let Some(u) = self.universes.lock().get(&cfg.id) {
            return Ok(Arc::clone(u));
        }
        let c = cfg.clone();
        let u =
            tokio::task::spawn_blocking(move || artha_engine::market_for(&c).map(|m| m.universe().clone()))
                .await
                .map_err(|e| ApiError::internal(format!("universe task failed: {e}")))??;
        let u = Arc::new(u);
        let mut m = self.universes.lock();
        if m.len() > 64 {
            m.clear();
        }
        m.insert(cfg.id.clone(), Arc::clone(&u));
        Ok(u)
    }

    /// The data of `cfg` covering at least `sessions` sessions, generating it on a blocking task when needed.
    pub async fn get(&self, cfg: &RunConfig, sessions: u32) -> ApiResult<Arc<RegenData>> {
        let sessions = sessions.clamp(1, cfg.sessions.max(1));
        if let Some(d) = self.lookup(&cfg.id, sessions) {
            return Ok(d);
        }
        let c = cfg.clone();
        let data = tokio::task::spawn_blocking(move || RegenData::generate(&c, sessions))
            .await
            .map_err(|e| ApiError::internal(format!("regeneration failed: {e}")))??;
        let data = Arc::new(data);
        let mut e = self.entries.lock();
        e.retain(|(id, _)| id != &cfg.id);
        e.insert(0, (cfg.id.clone(), Arc::clone(&data)));
        e.truncate(2);
        Ok(data)
    }

    fn lookup(&self, id: &RunId, sessions: u32) -> Option<Arc<RegenData>> {
        let e = self.entries.lock();
        e.iter()
            .find(|(i, d)| i == id && d.sessions >= sessions)
            .map(|(_, d)| Arc::clone(d))
    }
}
