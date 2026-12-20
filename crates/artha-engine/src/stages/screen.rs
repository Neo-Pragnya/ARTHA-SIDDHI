//! Stage 5 — screener (docs/06 §6): a focused scan every five minutes of the regular session and a
//! daily ranking at the close. Pump-pattern risk and volatility forecasts are refreshed per scan.

use crate::kernel::Kernel;
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::SymbolId;
use artha_core::time::Ts;
use artha_exec::Broker;
use artha_screener::{ScanInput, scan};
use siddhi_patterns::pump_risk;

/// Credibility from which a catalyst counts as "recent" for the screener (docs/06 §6).
const CREDIBLE: f64 = 0.6;

impl Kernel {
    /// Stage 5 at a scan minute.
    pub(crate) fn stage_screen(&mut self, ts: Ts, out: &mut Vec<OutputEvent>) {
        let m = self.clock.minute(ts).unwrap_or(0);
        self.run_scan(ts, m, out, true);
    }

    /// Runs one scan with `minute` regular minutes completed; `focused` scans arm the next
    /// invalidation check.
    pub(crate) fn run_scan(&mut self, ts: Ts, minute: u16, out: &mut Vec<OutputEvent>, focused: bool) {
        let n = self.inputs.n();
        for s in 0..n {
            let sid = SymbolId(s as u32);
            self.scan.vol[s] = self.models.vol.forecast(sid, minute, self.market.rv_today[s]);
            let info = &self.inputs.universe.symbols[s];
            self.scan.pump[s] = Some(pump_risk(info, self.models.features[s].features()));
        }
        let held = self.held_flags();
        let inputs: Vec<ScanInput<'_>> = (0..n)
            .map(|s| ScanInput {
                features: self.models.features[s].features(),
                vol: self.scan.vol[s].as_ref(),
                pump: self.scan.pump[s].as_ref(),
                recent_catalyst: self.market.catalysts[s]
                    .iter()
                    .any(|c| c.credibility >= CREDIBLE && c.ts <= ts),
                held: held[s],
            })
            .collect();
        let candidates = scan(&self.inputs.cfg.screener, &inputs, &self.inputs.universe);
        for c in &candidates {
            self.scan.by_symbol[c.symbol.index()] = Some(c.clone());
        }
        self.emit.push(
            out,
            ts,
            OutputBody::ScreenerUpdated {
                candidates: candidates.clone(),
            },
        );
        self.scan.candidates = candidates;
        if focused {
            self.scan.last_scan = Some(ts);
            self.scan.invalidation_due = true;
        }
    }

    /// Per symbol: an open position or a working order.
    pub(crate) fn held_flags(&self) -> Vec<bool> {
        let mut held = vec![false; self.inputs.n()];
        for p in self.book.portfolio.positions().all() {
            held[p.symbol.index()] = true;
        }
        for o in self.book.broker.working() {
            if let Some(h) = held.get_mut(o.intent.symbol.index()) {
                *h = true;
            }
        }
        held
    }
}
