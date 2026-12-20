//! `PortfolioView`: the cheap borrowed read model that the allocator and the risk gate both take.

use crate::arith::frac_floor;
use crate::positions::{EntryMeta, position_risk};
use artha_core::ids::{IntentId, SymbolId};
use artha_core::ledger::{BucketState, CashState, Position};
use artha_core::money::Money;
use artha_core::time::{BucketId, Ts};

/// A working entry (buy) order and what it has committed: remaining reservation and planned risk.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkingEntry {
    /// Order intent.
    pub intent: IntentId,
    /// Symbol.
    pub symbol: SymbolId,
    /// Capital bucket whose envelope it uses.
    pub bucket: BucketId,
    /// Ordered shares.
    pub qty: i64,
    /// Shares filled so far.
    pub filled: i64,
    /// Remaining reservation (mirror of the ledger), micro-dollars.
    pub reserved: Money,
    /// Planned loss per share, micro-dollars: `r_per_share + est_cost_per_share` rounded up for a
    /// plan; for a manual entry the reserved price per share less the stop (all of it without one).
    pub risk_per_share: i64,
    /// Origin of the position the fills open.
    pub meta: EntryMeta,
}

impl WorkingEntry {
    /// Planned risk of the unfilled remainder: `(qty − filled) × risk_per_share`.
    pub fn risk(&self) -> Money {
        crate::arith::times((self.qty - self.filled).max(0), self.risk_per_share)
    }
}

/// The portfolio as the allocator and the gate read it. Copying it is cheap: it borrows slices.
///
/// Fields are public so that a caller (or a test) can build one directly; [`crate::Portfolio::view`]
/// builds it from the live book. All amounts are micro-dollars.
#[derive(Debug, Clone, Copy)]
pub struct PortfolioView<'a> {
    /// Time of the view.
    pub as_of: Ts,
    /// Cash.
    pub cash: CashState,
    /// Current equity: settled + unsettled + market value of positions.
    pub equity: Money,
    /// Equity at session open (sizing and daily-loss base).
    pub equity_at_open: Money,
    /// Highest equity seen.
    pub peak_equity: Money,
    /// Open positions.
    pub positions: &'a [Position],
    /// Working entry orders.
    pub working: &'a [WorkingEntry],
    /// Bucket states, in policy order.
    pub buckets: &'a [BucketState],
}

impl PortfolioView<'_> {
    /// Cash available for new orders: `settled − reserved`.
    pub fn available(&self) -> Money {
        self.cash.available()
    }

    /// Result today: `equity − equity_at_open`.
    pub fn day_pnl(&self) -> Money {
        self.equity - self.equity_at_open
    }

    /// Drawdown from the peak as a decimal (0.05 = 5%); 0 when the peak is not positive.
    pub fn drawdown(&self) -> f64 {
        if self.peak_equity.micros() <= 0 {
            return 0.0;
        }
        ((self.peak_equity - self.equity).dollars() / self.peak_equity.dollars()).max(0.0)
    }

    /// The open position in `symbol`, if any.
    pub fn position(&self, symbol: SymbolId) -> Option<&Position> {
        self.positions.iter().find(|p| p.symbol == symbol)
    }

    /// The state of bucket `id`, if configured.
    pub fn bucket(&self, id: BucketId) -> Option<&BucketState> {
        self.buckets.iter().find(|b| b.id == id)
    }

    /// True when `symbol` has an open position or a working entry.
    pub fn occupies(&self, symbol: SymbolId) -> bool {
        self.position(symbol).is_some() || self.working.iter().any(|w| w.symbol == symbol)
    }

    /// Positions plus working entries, counted once per symbol.
    pub fn open_slots(&self) -> u32 {
        let mut symbols: Vec<SymbolId> = self
            .positions
            .iter()
            .map(|p| p.symbol)
            .chain(self.working.iter().map(|w| w.symbol))
            .collect();
        symbols.sort_unstable();
        symbols.dedup();
        symbols.len() as u32
    }

    /// Exposure in `symbol`: position market value plus remaining reservations of working entries.
    pub fn symbol_exposure(&self, symbol: SymbolId) -> Money {
        self.exposure_where(|s| s == symbol)
    }

    /// Exposure over the symbols selected by `pick` (e.g. one sector).
    pub fn exposure_where(&self, pick: impl Fn(SymbolId) -> bool) -> Money {
        let held: Money = self
            .positions
            .iter()
            .filter(|p| pick(p.symbol))
            .map(|p| Money::notional(p.last_px, p.qty))
            .sum();
        let working: Money = self
            .working
            .iter()
            .filter(|w| pick(w.symbol))
            .map(|w| w.reserved)
            .sum();
        held + working
    }

    /// Gross committed exposure: market value of positions plus working reservations.
    pub fn gross_committed(&self) -> Money {
        self.exposure_where(|_| true)
    }

    /// Open risk of positions: `Σ max(0, cost − qty × stop)` (whole cost without a stop).
    pub fn open_risk(&self) -> Money {
        self.positions.iter().map(position_risk).sum()
    }

    /// Open risk of positions plus the planned risk of working entries' unfilled remainders.
    pub fn committed_risk(&self) -> Money {
        self.open_risk() + self.working.iter().map(WorkingEntry::risk).sum()
    }

    /// `floor(frac × equity)`: a limit stated as a fraction of current equity.
    pub fn frac_of_equity(&self, frac: f64) -> Money {
        frac_floor(self.equity, frac)
    }

    /// `floor(frac × equity_at_open)`: a limit stated as a fraction of equity at session open.
    pub fn frac_of_open_equity(&self, frac: f64) -> Money {
        frac_floor(self.equity_at_open, frac)
    }

    /// `floor(frac × peak_equity)`: the drawdown allowance.
    pub fn frac_of_peak(&self, frac: f64) -> Money {
        frac_floor(self.peak_equity, frac)
    }
}
