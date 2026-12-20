//! Flattened rows for the console: screener rows (docs/04 §5), quote rows and symbol details,
//! built from a snapshot's features and inference.

use crate::driver::snapshot::{BarCache, Snapshot};
use crate::dto::{ScreenerRow, TopPattern};
use artha_core::features::FeatureSet;
use artha_core::ids::SymbolId;
use artha_core::inference::InferenceResult;
use artha_core::market::Universe;
use artha_core::num::finite;
use artha_core::screener::ScreenerCandidate;
use artha_core::time::Timeframe;
use std::collections::BTreeSet;

/// Closes in a screener row's sparkline.
pub const SPARK_LEN: usize = 40;

/// Change since the previous close (decimal): `last / prev_close − 1`.
pub fn change_pct(f: &FeatureSet) -> Option<f64> {
    let last = f.intraday.last.or(f.daily.close)?;
    let prev = f.intraday.prev_close.or(f.daily.prev_close)?;
    if prev > 0.0 {
        finite(last / prev - 1.0)
    } else {
        None
    }
}

/// The most probable intraday pattern with its whole probability (value, interval, status, cases).
pub fn top_pattern(inf: &InferenceResult) -> Option<TopPattern> {
    inf.intraday
        .iter()
        .max_by(|a, b| a.prob.p.total_cmp(&b.prob.p))
        .map(|h| TopPattern {
            kind: h.kind,
            prob: h.prob,
        })
}

/// What a row is built from.
pub struct RowSource<'a> {
    /// Universe of the run.
    pub universe: &'a Universe,
    /// Features by symbol (active run only).
    pub features: Option<&'a [Option<FeatureSet>]>,
    /// Inference by symbol (active run only).
    pub inference: Option<&'a [Option<InferenceResult>]>,
    /// Symbols with a live plan.
    pub plan_symbols: Option<&'a BTreeSet<SymbolId>>,
    /// Symbols with an open position.
    pub position_symbols: BTreeSet<SymbolId>,
    /// One-minute bars for the sparkline.
    pub bars: Option<&'a BarCache>,
}

impl<'a> RowSource<'a> {
    /// The source of the active run's rows.
    pub fn active(s: &'a Snapshot, bars: Option<&'a BarCache>) -> Self {
        Self {
            universe: &s.universe,
            features: Some(&s.features),
            inference: Some(&s.inference),
            plan_symbols: Some(&s.plan_symbols),
            position_symbols: s
                .positions
                .iter()
                .filter(|p| p.qty != 0)
                .map(|p| p.symbol)
                .collect(),
            bars,
        }
    }
}

/// Screener rows for `candidates`, in their order.
pub fn screener_rows(candidates: &[ScreenerCandidate], src: &RowSource<'_>) -> Vec<ScreenerRow> {
    candidates.iter().map(|c| screener_row(c, src)).collect()
}

fn screener_row(c: &ScreenerCandidate, src: &RowSource<'_>) -> ScreenerRow {
    let i = c.symbol.index();
    let f = src.features.and_then(|v| v.get(i)).and_then(Option::as_ref);
    let inf = src.inference.and_then(|v| v.get(i)).and_then(Option::as_ref);
    let top_pattern = inf.and_then(top_pattern);
    let spark = src.bars.map_or_else(Vec::new, |b| {
        let bars = b.bars(c.symbol, Timeframe::M1);
        bars[bars.len().saturating_sub(SPARK_LEN)..]
            .iter()
            .map(|b| b.c)
            .collect()
    });
    ScreenerRow {
        candidate: c.clone(),
        ticker: src
            .universe
            .get(c.symbol)
            .map_or_else(|| format!("#{}", c.symbol.0), |s| s.ticker.clone()),
        last: f.and_then(|f| f.intraday.last.or(f.daily.close)),
        change_pct: f.and_then(change_pct),
        gap_pct: f.and_then(|f| f.intraday.gap_pct),
        rvol: f.and_then(|f| f.intraday.rvol_tod),
        atr_pct: f.and_then(|f| f.daily.atr_pct),
        dollar_volume: f.and_then(|f| f.intraday.dollar_volume),
        spread_bps: f.and_then(|f| f.intraday.spread_bps),
        top_pattern,
        has_plan: src.plan_symbols.is_some_and(|p| p.contains(&c.symbol)),
        has_position: src.position_symbols.contains(&c.symbol),
        spark,
    }
}

/// One compact quote row `[ticker, last, change_pct, rvol]`, when the symbol has a last price.
pub fn quote_row(universe: &Universe, f: &FeatureSet) -> Option<serde_json::Value> {
    let last = f.intraday.last.or(f.daily.close)?;
    let ticker = &universe.get(f.symbol)?.ticker;
    Some(serde_json::json!([
        ticker,
        last,
        change_pct(f),
        f.intraday.rvol_tod
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WP-33 item 1: the screener's top pattern carries the whole `Prob` of the most probable day type.
    #[test]
    fn top_pattern_keeps_the_whole_probability() {
        let inf = artha_core::samples::inference();
        let best = inf
            .intraday
            .iter()
            .max_by(|a, b| a.prob.p.total_cmp(&b.prob.p))
            .unwrap();
        let tp = top_pattern(&inf).unwrap();
        assert_eq!(tp.kind, best.kind);
        assert_eq!(tp.prob, best.prob);
        let mut empty = inf;
        empty.intraday.clear();
        assert!(top_pattern(&empty).is_none());
    }
}
