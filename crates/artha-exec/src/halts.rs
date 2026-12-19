//! Which symbols are halted during a minute (docs/10 §3.7).

use artha_core::ids::SymbolId;
use artha_core::market::Halt;
use artha_core::time::{MINUTE_MS, Ts};
use std::collections::BTreeMap;

/// Known halts per symbol. A bar `[ts − 1 min, ts)` is halted when it overlaps `[start, end)`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HaltBook {
    halts: BTreeMap<SymbolId, Vec<Halt>>,
}

impl HaltBook {
    /// Records a halt start (`end = None`) or its end (matched to the open halt with the same start).
    pub fn record(&mut self, halt: &Halt) {
        let list = self.halts.entry(halt.symbol).or_default();
        if let Some(h) = list.iter_mut().find(|h| h.start == halt.start) {
            h.end = halt.end;
            h.code = halt.code;
        } else if halt.end.is_some()
            && let Some(h) = list.iter_mut().find(|h| h.end.is_none())
        {
            // An end whose start was not seen with the same time closes the open halt.
            h.end = halt.end;
        } else {
            list.push(*halt);
        }
    }

    /// True when the minute bar closing at `ts` overlaps a halt of `symbol`.
    pub fn is_halted(&self, symbol: SymbolId, ts: Ts) -> bool {
        let bar_open = ts.plus_ms(-MINUTE_MS);
        self.halts.get(&symbol).is_some_and(|list| {
            list.iter()
                .any(|h| h.start < ts && h.end.is_none_or(|e| e > bar_open))
        })
    }

    /// Forgets halts that ended before the bar closing at `ts` began.
    pub fn prune(&mut self, ts: Ts) {
        let bar_open = ts.plus_ms(-MINUTE_MS);
        for list in self.halts.values_mut() {
            list.retain(|h| h.end.is_none_or(|e| e > bar_open));
        }
        self.halts.retain(|_, l| !l.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use artha_core::market::HaltCode;

    #[test]
    fn halt_window_covers_overlapping_bars_only() {
        let t0 = Ts::from_millis(10 * MINUTE_MS);
        let mut book = HaltBook::default();
        let start = t0.plus_ms(30_000);
        book.record(&Halt {
            symbol: SymbolId(1),
            start,
            end: None,
            code: HaltCode::Volatility,
        });
        assert!(!book.is_halted(SymbolId(1), t0));
        assert!(book.is_halted(SymbolId(1), t0.plus_minutes(1)));
        assert!(book.is_halted(SymbolId(1), t0.plus_minutes(5)));
        assert!(!book.is_halted(SymbolId(2), t0.plus_minutes(1)));
        let end = start.plus_minutes(5);
        book.record(&Halt {
            symbol: SymbolId(1),
            start,
            end: Some(end),
            code: HaltCode::Volatility,
        });
        // The bar that contains the end still overlaps; the next one does not.
        assert!(book.is_halted(SymbolId(1), t0.plus_minutes(6)));
        assert!(!book.is_halted(SymbolId(1), t0.plus_minutes(7)));
        book.prune(t0.plus_minutes(7));
        assert_eq!(book, HaltBook::default());
    }
}
