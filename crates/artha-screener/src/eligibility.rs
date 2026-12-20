//! Eligibility rules of docs/06 §6.1, evaluated in order; every failing rule is recorded.

use crate::config::ScreenerConfig;
use artha_core::prelude::*;

/// The failed eligibility rules of one symbol, in the evaluation order of docs/06 §6.1.
///
/// `info` is `None` when the symbol is not in the universe (recorded as `Excluded`). A rule whose
/// input is missing fails with its low-side code (`PriceBelowMin`, `DollarVolumeLow`, `AtrPctLow`,
/// `SpreadWide`): eligibility is never assumed. A missing pump-pattern estimate does not reject.
pub fn rejections(
    cfg: &ScreenerConfig,
    fs: &FeatureSet,
    info: Option<&SymbolInfo>,
    benchmark: SymbolId,
    pump: Option<&PumpRisk>,
) -> Vec<RejectCode> {
    let mut out = Vec::new();
    let is_benchmark = fs.symbol == benchmark || info.is_some_and(|i| i.is_benchmark);
    if is_benchmark {
        out.push(RejectCode::Benchmark);
    }
    if info.is_none_or(|i| cfg.excluded.contains(&i.ticker)) {
        out.push(RejectCode::Excluded);
    }
    if !fs.quality.warm {
        out.push(RejectCode::NotWarm);
    }
    if fs.quality.stale {
        out.push(RejectCode::StaleData);
    }
    if fs.quality.halted {
        out.push(RejectCode::Halted);
    }
    match fs.intraday.last {
        Some(last) if last >= cfg.min_price => {
            if last > cfg.max_price {
                out.push(RejectCode::PriceAboveMax);
            }
        }
        _ => out.push(RejectCode::PriceBelowMin),
    }
    if fs.daily.dollar_adv20.is_none_or(|v| v < cfg.min_dollar_adv) {
        out.push(RejectCode::DollarVolumeLow);
    }
    match fs.daily.atr_pct {
        Some(a) if a >= cfg.min_atr_pct => {
            if a > cfg.max_atr_pct {
                out.push(RejectCode::AtrPctHigh);
            }
        }
        _ => out.push(RejectCode::AtrPctLow),
    }
    if fs.intraday.spread_bps.is_none_or(|s| s > cfg.max_spread_bps) {
        out.push(RejectCode::SpreadWide);
    }
    if pump.is_some_and(|p| p.score >= cfg.pump_block) {
        out.push(RejectCode::PumpRisk);
    }
    out
}
