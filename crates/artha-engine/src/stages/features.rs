//! Stage 4 — features (docs/06): every symbol's state takes its one-minute bar; the kernel also
//! keeps today's regular-session returns for the volatility model and feeds the day-type filter
//! at each 5-minute close.

use crate::kernel::Kernel;
use artha_core::ids::SymbolId;
use artha_core::market::{Bar, Quote};
use artha_core::time::{Session, Ts};

impl Kernel {
    /// Stage 4 at a minute close (bars are cleaned and sorted by symbol).
    pub(crate) fn stage_features(&mut self, ts: Ts, bars: &[(SymbolId, Bar)], quotes: &[(SymbolId, Quote)]) {
        let _ = ts;
        let open = self.clock.bounds.map(|b| b.open);
        let mut qi = 0usize;
        for (sym, bar) in bars {
            let s = sym.index();
            while qi < quotes.len() && quotes[qi].0 < *sym {
                qi += 1;
            }
            let quote = quotes.get(qi).filter(|(q, _)| q == sym).map(|(_, q)| q);
            self.models.features[s].on_minute(bar, quote, None);
            self.market.last_close[s] = Some(bar.c);
            let Some(open) = open else { continue };
            if bar.session != Session::Regular || bar.ts < open || !self.clock.in_session {
                continue;
            }
            let k = bar.ts.minutes_since(open) as usize;
            let mem = &mut self.market;
            if mem.reg_open[s].is_none() {
                mem.reg_open[s] = Some(bar.o);
                if let Some(sig) = self.models.sigma_open[s] {
                    self.models.filters[s].reset(sig, bar.o);
                }
            }
            let prev = mem.reg_last[s].unwrap_or(bar.o);
            let lr = (bar.c / prev).ln();
            let sq = if lr.is_finite() { lr * lr } else { 0.0 };
            if let Some(slot) = mem.sq_returns[s].get_mut(k) {
                *slot = sq;
            }
            mem.rv_today[s] += sq;
            mem.reg_last[s] = Some(bar.c);
            mem.volume_today[s] += bar.v;
            mem.minutes_today[s] += 1;
            let done = k as u16 + 1;
            if done.is_multiple_of(5) {
                self.models.filters[s].on_bar_5m(bar.c, done);
            }
        }
    }
}
