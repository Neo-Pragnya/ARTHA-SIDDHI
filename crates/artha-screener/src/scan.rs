//! The scan: evaluate every symbol, rank the eligible ones, keep the top and the held (docs/06 §6).

use crate::config::ScreenerConfig;
use crate::eligibility::rejections;
use crate::score::{score, tags};
use artha_core::prelude::*;
use std::cmp::Ordering;

/// Everything the screener reads about one symbol at one scan.
#[derive(Debug, Clone, Copy)]
pub struct ScanInput<'a> {
    /// Latest features of the symbol.
    pub features: &'a FeatureSet,
    /// Latest volatility forecast, if the model has one for this symbol.
    pub vol: Option<&'a VolForecast>,
    /// Pump-pattern risk from `siddhi-patterns`, if computed.
    pub pump: Option<&'a PumpRisk>,
    /// A credible catalyst item (`credibility ≥ 0.6`) in the last session; the engine decides.
    pub recent_catalyst: bool,
    /// The symbol has an open position or a working order: always kept in the scan output.
    pub held: bool,
}

/// One symbol's candidate: eligibility, score, tags and components; `rank` is `None` here.
pub fn evaluate(cfg: &ScreenerConfig, input: &ScanInput<'_>, universe: &Universe) -> ScreenerCandidate {
    let fs = input.features;
    let info = universe.get(fs.symbol);
    let rej = rejections(cfg, fs, info, universe.benchmark, input.pump);
    let (score, components) = score(cfg, fs, input.vol, input.recent_catalyst);
    ScreenerCandidate {
        symbol: fs.symbol,
        as_of: fs.as_of,
        eligible: rej.is_empty(),
        rejections: rej,
        score,
        rank: None,
        tags: tags(cfg, fs, input.vol, input.recent_catalyst, input.pump),
        components,
        pump_risk: input.pump.cloned(),
    }
}

/// Best score first, ties by `SymbolId`: a total order, so the result does not depend on input order.
fn by_score(a: &ScreenerCandidate, b: &ScreenerCandidate) -> Ordering {
    b.score.total_cmp(&a.score).then(a.symbol.cmp(&b.symbol))
}

/// Scan a universe: one candidate per input, ranked and cut (docs/06 §6.2).
///
/// Output order: eligible symbols by rank (1-based among all eligible), keeping the top
/// `max_candidates` plus every held eligible symbol; then rejected symbols by score, keeping the
/// best `max_rejected` plus every held rejected symbol. Expects one input per symbol. The result
/// depends only on the set of inputs, never on their order.
pub fn scan(cfg: &ScreenerConfig, inputs: &[ScanInput<'_>], universe: &Universe) -> Vec<ScreenerCandidate> {
    let mut eligible = Vec::new();
    let mut rejected = Vec::new();
    for input in inputs {
        let c = evaluate(cfg, input, universe);
        if c.eligible {
            eligible.push((c, input.held));
        } else {
            rejected.push((c, input.held));
        }
    }
    eligible.sort_by(|a, b| by_score(&a.0, &b.0));
    rejected.sort_by(|a, b| by_score(&a.0, &b.0));

    let mut out = Vec::with_capacity(cfg.max_candidates as usize + cfg.max_rejected as usize);
    for (i, (mut c, held)) in eligible.into_iter().enumerate() {
        if i < cfg.max_candidates as usize || held {
            c.rank = Some(i as u32 + 1);
            out.push(c);
        }
    }
    let mut kept = 0usize;
    for (c, held) in rejected {
        if held {
            out.push(c);
        } else if kept < cfg.max_rejected as usize {
            kept += 1;
            out.push(c);
        }
    }
    out
}
