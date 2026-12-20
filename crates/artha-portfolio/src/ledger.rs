//! The cash ledger: settled, unsettled and reserved cash, T+1 settlement and the entry log (docs/09 §2).

use crate::error::LedgerError;
use artha_core::ids::{FillId, IntentId, OrderId, SymbolId};
use artha_core::ledger::{CashState, LedgerEntry, LedgerKind};
use artha_core::money::Money;
use artha_core::order::{Fill, OrderIntent, OrderSide};
use artha_core::time::{TradingDay, Ts};
use std::collections::BTreeMap;

/// Sale proceeds waiting for their settlement day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingSettlement {
    /// Net proceeds.
    pub amount: Money,
    /// Trading day on which they become settled cash.
    pub settles_on: TradingDay,
}

/// The reservation of one working buy order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Reservation {
    total: Money,
    released: Money,
    filled: i64,
}

impl Reservation {
    fn remaining(&self) -> Money {
        self.total - self.released
    }
}

/// One change to cash before it is numbered and stamped with the resulting state.
#[derive(Clone, Copy)]
struct Delta {
    kind: LedgerKind,
    settled: Money,
    unsettled: Money,
    reserved: Money,
    symbol: Option<SymbolId>,
    fill: Option<FillId>,
    order: Option<OrderId>,
    settles_on: Option<TradingDay>,
}

impl Delta {
    fn of(kind: LedgerKind) -> Self {
        Self {
            kind,
            settled: Money::ZERO,
            unsettled: Money::ZERO,
            reserved: Money::ZERO,
            symbol: None,
            fill: None,
            order: None,
            settles_on: None,
        }
    }

    fn for_fill(kind: LedgerKind, fill: &Fill) -> Self {
        Self {
            symbol: Some(fill.symbol),
            fill: Some(fill.id),
            order: Some(fill.order),
            ..Self::of(kind)
        }
    }
}

/// A simulated cash account: purchases from settled cash, sale proceeds settle on the next session.
///
/// Every change is a [`LedgerEntry`] carrying the resulting [`CashState`]; the full history is kept
/// so that [`Ledger::check_invariants`] can replay it from the deposit.
#[derive(Debug, Clone)]
pub struct Ledger {
    cash: CashState,
    pending: Vec<PendingSettlement>,
    reservations: BTreeMap<IntentId, Reservation>,
    entries: Vec<LedgerEntry>,
    drained: usize,
}

impl Ledger {
    /// Opens the account with a `Deposit` of `starting_cash` (micro-dollars) at `ts`.
    pub fn open(starting_cash: Money, ts: Ts) -> Self {
        let mut l = Self {
            cash: CashState::default(),
            pending: Vec::new(),
            reservations: BTreeMap::new(),
            entries: Vec::new(),
            drained: 0,
        };
        l.push(
            ts,
            Delta {
                settled: starting_cash,
                ..Delta::of(LedgerKind::Deposit)
            },
        );
        l
    }

    fn push(&mut self, ts: Ts, d: Delta) {
        let Delta {
            kind,
            settled,
            unsettled,
            reserved,
            symbol,
            fill,
            order,
            settles_on,
        } = d;
        self.cash.settled += settled;
        self.cash.unsettled += unsettled;
        self.cash.reserved += reserved;
        let seq = self.entries.len() as u64 + 1;
        self.entries.push(LedgerEntry {
            seq,
            ts,
            kind,
            symbol,
            fill,
            order,
            d_settled: settled,
            d_unsettled: unsettled,
            d_reserved: reserved,
            after: self.cash,
            settles_on,
        });
    }

    /// Reserves `amount` of settled cash for the working buy `order`.
    ///
    /// Refused, with the ledger unchanged, when the amount is not positive, the order already holds a
    /// reservation, or `reserved + amount > settled` (`InsufficientCash`, even if the gate was skipped).
    pub fn reserve(&mut self, order: IntentId, amount: Money, ts: Ts) -> Result<(), LedgerError> {
        if amount.micros() <= 0 {
            return Err(LedgerError::NonPositive(amount));
        }
        if self.reservations.contains_key(&order) {
            return Err(LedgerError::DuplicateReservation(order));
        }
        let available = self.cash.available();
        let fits = self
            .cash
            .reserved
            .checked_add(amount)
            .is_some_and(|r| r <= self.cash.settled);
        if !fits {
            return Err(LedgerError::InsufficientCash {
                need: amount,
                available,
            });
        }
        self.reservations.insert(
            order,
            Reservation {
                total: amount,
                released: Money::ZERO,
                filled: 0,
            },
        );
        self.push(
            ts,
            Delta {
                reserved: amount,
                ..Delta::of(LedgerKind::Reserve)
            },
        );
        Ok(())
    }

    /// Releases whatever remains of `order`'s reservation (cancelled, expired or rejected entry).
    pub fn release(&mut self, order: IntentId, ts: Ts) {
        let Some(r) = self.reservations.remove(&order) else {
            return;
        };
        let rest = r.remaining();
        if rest.micros() != 0 {
            self.push(
                ts,
                Delta {
                    reserved: -rest,
                    ..Delta::of(LedgerKind::Release)
                },
            );
        }
    }

    /// Books a fill. A buy releases the reservation share of the filled quantity, then pays
    /// `qty × px` and its fee from settled cash; a sell adds `qty × px − fees` to unsettled cash,
    /// settling on `next_day`. Notional is [`Money::notional`] at the fill's price exactly as stated.
    pub fn apply_fill(&mut self, fill: &Fill, intent: &OrderIntent, next_day: TradingDay) {
        let notional = Money::notional(fill.px, fill.qty);
        match fill.side {
            OrderSide::Buy => {
                if let Some(r) = self.reservations.get_mut(&intent.id) {
                    r.filled = r.filled.saturating_add(fill.qty);
                    let target = if intent.qty <= 0 || r.filled >= intent.qty {
                        r.total
                    } else {
                        let t = i128::from(r.total.micros()) * i128::from(r.filled) / i128::from(intent.qty);
                        Money::from_micros(t as i64)
                    };
                    let release = target - r.released;
                    r.released = target;
                    let done = r.remaining().is_zero();
                    if done {
                        self.reservations.remove(&intent.id);
                    }
                    if release.micros() != 0 {
                        self.push(
                            fill.ts,
                            Delta {
                                reserved: -release,
                                ..Delta::for_fill(LedgerKind::Release, fill)
                            },
                        );
                    }
                }
                self.push(
                    fill.ts,
                    Delta {
                        settled: -notional,
                        ..Delta::for_fill(LedgerKind::Buy, fill)
                    },
                );
                if fill.fees.micros() != 0 {
                    self.push(
                        fill.ts,
                        Delta {
                            settled: -fill.fees,
                            ..Delta::for_fill(LedgerKind::Fee, fill)
                        },
                    );
                }
            }
            OrderSide::Sell => {
                let net = notional - fill.fees;
                self.pending.push(PendingSettlement {
                    amount: net,
                    settles_on: next_day,
                });
                self.push(
                    fill.ts,
                    Delta {
                        unsettled: net,
                        settles_on: Some(next_day),
                        ..Delta::for_fill(LedgerKind::Sell, fill)
                    },
                );
            }
        }
    }

    /// Session open: every pending settlement due on or before `today` moves to settled cash,
    /// one `Settle` entry each, in the order they were recorded.
    pub fn settle(&mut self, today: TradingDay, ts: Ts) {
        let (due, rest): (Vec<_>, Vec<_>) = self.pending.iter().partition(|p| p.settles_on <= today);
        self.pending = rest;
        for p in due {
            self.push(
                ts,
                Delta {
                    settled: p.amount,
                    unsettled: -p.amount,
                    settles_on: Some(p.settles_on),
                    ..Delta::of(LedgerKind::Settle)
                },
            );
        }
    }

    /// Current cash state.
    pub fn cash(&self) -> CashState {
        self.cash
    }

    /// Remaining reservation of a working buy order (zero if none).
    pub fn reserved_for(&self, order: IntentId) -> Money {
        self.reservations
            .get(&order)
            .map_or(Money::ZERO, Reservation::remaining)
    }

    /// Pending settlements, in recording order.
    pub fn pending(&self) -> &[PendingSettlement] {
        &self.pending
    }

    /// Every entry since the deposit, in sequence order.
    pub fn entries(&self) -> &[LedgerEntry] {
        &self.entries
    }

    /// Entries recorded since the previous drain (the kernel emits them as output events).
    pub fn drain_entries(&mut self) -> Vec<LedgerEntry> {
        let out = self.entries[self.drained..].to_vec();
        self.drained = self.entries.len();
        out
    }

    /// Checks invariants 1 and 4 of docs/13 §2 plus the internal books: non-negative cash,
    /// `reserved ≤ settled`, pending settlements sum to `unsettled`, reservations sum to `reserved`,
    /// and the entries replay from the deposit to the current state.
    pub fn check_invariants(&self) -> Result<(), String> {
        let c = self.cash;
        if c.settled.is_negative() || c.unsettled.is_negative() || c.reserved.is_negative() {
            return Err(format!("negative cash: {c:?}"));
        }
        if c.reserved > c.settled {
            return Err(format!("reserved {} exceeds settled {}", c.reserved, c.settled));
        }
        let pending: Money = self.pending.iter().map(|p| p.amount).sum();
        if pending != c.unsettled {
            return Err(format!(
                "pending settlements {pending} differ from unsettled {}",
                c.unsettled
            ));
        }
        let reserved: Money = self.reservations.values().map(Reservation::remaining).sum();
        if reserved != c.reserved {
            return Err(format!(
                "reservations {reserved} differ from reserved {}",
                c.reserved
            ));
        }
        let replayed = replay(&self.entries)?;
        if replayed != c {
            return Err(format!("replay gives {replayed:?}, state is {c:?}"));
        }
        Ok(())
    }
}

/// Replays entries from an empty account: checks sequence numbers and every stored `after`,
/// and returns the final cash state.
pub fn replay(entries: &[LedgerEntry]) -> Result<CashState, String> {
    let mut c = CashState::default();
    for (i, e) in entries.iter().enumerate() {
        if e.seq != i as u64 + 1 {
            return Err(format!("entry {i} has seq {}", e.seq));
        }
        c.settled += e.d_settled;
        c.unsettled += e.d_unsettled;
        c.reserved += e.d_reserved;
        if c != e.after {
            return Err(format!(
                "entry {} stores {:?}, replay gives {c:?}",
                e.seq, e.after
            ));
        }
    }
    Ok(c)
}
