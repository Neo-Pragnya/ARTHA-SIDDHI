//! Positions: quantity-weighted cost, realised result per reducing fill, excursions, and the
//! `Trade` emitted when a position returns to zero (docs/09 §3, docs/11 §2).

use crate::error::PortfolioError;
use artha_core::ids::{PlanId, SymbolId, TradeId};
use artha_core::inference::{PatternKind, RegimeState};
use artha_core::ledger::Position;
use artha_core::money::Money;
use artha_core::order::{Fill, OrderSide};
use artha_core::plan::{StrategyRef, TradePlan};
use artha_core::time::BucketId;
use artha_core::trade::{ExitReason, Trade};

/// Where a position came from: what its `Trade` reports and which bucket's envelope it uses.
#[derive(Debug, Clone, PartialEq)]
pub struct EntryMeta {
    /// Plan, if any (`None` for a manual order).
    pub plan: Option<PlanId>,
    /// Strategy, if any.
    pub strategy: Option<StrategyRef>,
    /// Thesis, if any.
    pub thesis: Option<PatternKind>,
    /// Market regime at entry.
    pub regime: RegimeState,
    /// Capital bucket (the bucket in which the plan was created, docs/08 §2 rule 2).
    pub bucket: BucketId,
    /// Protective stop, dollars.
    pub stop_px: Option<f64>,
    /// Planned risk per share `R₁`, dollars; `None` → entry price − stop.
    pub r_per_share: Option<f64>,
    /// Estimated round-trip cost per share, dollars.
    pub est_cost_per_share: f64,
    /// The probability of the first target stated at entry.
    pub p_target: Option<f64>,
}

impl EntryMeta {
    /// Metadata of a plan's entry, with the regime most likely at plan time.
    pub fn from_plan(plan: &TradePlan, regime: RegimeState) -> Self {
        Self {
            plan: Some(plan.id),
            strategy: Some(plan.strategy.clone()),
            thesis: Some(plan.thesis),
            regime,
            bucket: plan.bucket,
            stop_px: Some(plan.stop_px),
            r_per_share: Some(plan.r_per_share),
            est_cost_per_share: plan.est_cost_per_share,
            p_target: Some(plan.outcome.p_target.p),
        }
    }

    /// Metadata of a manual entry in `bucket` with an optional stop.
    pub fn manual(bucket: BucketId, stop_px: Option<f64>, regime: RegimeState) -> Self {
        Self {
            plan: None,
            strategy: None,
            thesis: None,
            regime,
            bucket,
            stop_px,
            r_per_share: None,
            est_cost_per_share: 0.0,
            p_target: None,
        }
    }
}

/// What a fill did to the book.
#[derive(Debug, Clone, PartialEq)]
pub struct FillResult {
    /// Realised result of this fill (zero for a buy): proceeds − cost share − fee shares.
    pub realized: Money,
    /// The completed round trip, when the position returned to zero.
    pub trade: Option<Trade>,
}

/// Running totals of one position's round trip (parallel to its `Position`).
#[derive(Debug, Clone, PartialEq)]
struct Book {
    meta: EntryMeta,
    entry_qty: i64,
    entry_value: Money,
    exit_qty: i64,
    exit_value: Money,
    fees: Money,
    open_fees: Money,
    entry_slip: f64,
    exit_slip: f64,
}

/// One `Position` per symbol with a non-zero quantity, sorted by symbol.
#[derive(Debug, Clone, Default)]
pub struct Positions {
    positions: Vec<Position>,
    books: Vec<Book>,
    next_trade: u64,
}

/// `floor(m × part / whole)` in integers; `m` itself when `part ≥ whole`.
fn share_of(m: Money, part: i64, whole: i64) -> Money {
    if whole <= 0 || part >= whole {
        return m;
    }
    Money::from_micros((i128::from(m.micros()) * i128::from(part) / i128::from(whole)) as i64)
}

impl Positions {
    /// An empty book; trade ids start at 1.
    pub fn new() -> Self {
        Self {
            positions: Vec::new(),
            books: Vec::new(),
            next_trade: 1,
        }
    }

    /// Open positions, sorted by symbol.
    pub fn all(&self) -> &[Position] {
        &self.positions
    }

    /// The open position in `symbol`, if any.
    pub fn get(&self, symbol: SymbolId) -> Option<&Position> {
        self.find(symbol).ok().map(|i| &self.positions[i])
    }

    /// Entry metadata of the open position in `symbol`, if any.
    pub fn meta(&self, symbol: SymbolId) -> Option<&EntryMeta> {
        self.find(symbol).ok().map(|i| &self.books[i].meta)
    }

    fn find(&self, symbol: SymbolId) -> Result<usize, usize> {
        self.positions.binary_search_by_key(&symbol, |p| p.symbol)
    }

    /// Checks a fill against the book without changing it.
    pub fn validate(&self, fill: &Fill) -> Result<(), PortfolioError> {
        if fill.qty <= 0 || !fill.px.is_finite() || fill.px <= 0.0 {
            return Err(PortfolioError::InvalidFill(format!(
                "fill {:?}: qty {} px {}",
                fill.id, fill.qty, fill.px
            )));
        }
        if fill.side == OrderSide::Sell {
            let held = self.get(fill.symbol).map_or(0, |p| p.qty);
            if fill.qty > held {
                return Err(PortfolioError::Oversell {
                    symbol: fill.symbol,
                    qty: fill.qty,
                    held,
                });
            }
        }
        Ok(())
    }

    /// Applies a fill. A buy opens (with `meta`) or adds to the position; a sell reduces it and
    /// books the realised result; when the quantity reaches zero the position is removed and its
    /// `Trade` returned with `exit_reason`. Refused, unchanged, when [`Positions::validate`] fails.
    pub fn apply_fill(
        &mut self,
        fill: &Fill,
        meta: &EntryMeta,
        exit_reason: ExitReason,
    ) -> Result<FillResult, PortfolioError> {
        self.validate(fill)?;
        let notional = Money::notional(fill.px, fill.qty);
        let q = fill.qty as f64;
        match fill.side {
            OrderSide::Buy => {
                let i = match self.find(fill.symbol) {
                    Ok(i) => i,
                    Err(i) => {
                        self.positions.insert(i, Self::opened(fill, meta));
                        self.books.insert(i, Self::new_book(meta));
                        i
                    }
                };
                let (p, b) = (&mut self.positions[i], &mut self.books[i]);
                let held = p.qty as f64;
                p.avg_px = (p.avg_px * held + fill.px * q) / (held + q);
                p.qty += fill.qty;
                p.cost += notional;
                p.mfe_px = p.mfe_px.max(fill.px);
                p.mae_px = p.mae_px.min(fill.px);
                b.entry_qty += fill.qty;
                b.entry_value += notional;
                b.fees += fill.fees;
                b.open_fees += fill.fees;
                b.entry_slip += fill.slippage_bps * q;
                Self::revalue(p);
                Ok(FillResult {
                    realized: Money::ZERO,
                    trade: None,
                })
            }
            OrderSide::Sell => {
                let i = self.find(fill.symbol).map_err(|_| PortfolioError::Oversell {
                    symbol: fill.symbol,
                    qty: fill.qty,
                    held: 0,
                })?;
                let (p, b) = (&mut self.positions[i], &mut self.books[i]);
                let cost_part = share_of(p.cost, fill.qty, p.qty);
                let fee_part = share_of(b.open_fees, fill.qty, p.qty);
                let realized = notional - cost_part - fee_part - fill.fees;
                p.qty -= fill.qty;
                p.cost -= cost_part;
                p.realized += realized;
                p.mfe_px = p.mfe_px.max(fill.px);
                p.mae_px = p.mae_px.min(fill.px);
                b.open_fees -= fee_part;
                b.exit_qty += fill.qty;
                b.exit_value += notional;
                b.fees += fill.fees;
                b.exit_slip += fill.slippage_bps * q;
                Self::revalue(p);
                let trade = if p.qty == 0 {
                    let id = TradeId(self.next_trade.max(1));
                    self.next_trade = id.0 + 1;
                    let p = self.positions.remove(i);
                    let b = self.books.remove(i);
                    Some(Self::trade(id, &p, &b, fill, exit_reason))
                } else {
                    None
                };
                Ok(FillResult { realized, trade })
            }
        }
    }

    fn opened(fill: &Fill, meta: &EntryMeta) -> Position {
        Position {
            symbol: fill.symbol,
            qty: 0,
            avg_px: 0.0,
            cost: Money::ZERO,
            opened: fill.ts,
            plan: meta.plan,
            bucket: meta.bucket,
            stop_px: meta.stop_px,
            last_px: fill.px,
            unrealized: Money::ZERO,
            realized: Money::ZERO,
            mfe_px: fill.px,
            mae_px: fill.px,
        }
    }

    fn new_book(meta: &EntryMeta) -> Book {
        Book {
            meta: meta.clone(),
            entry_qty: 0,
            entry_value: Money::ZERO,
            exit_qty: 0,
            exit_value: Money::ZERO,
            fees: Money::ZERO,
            open_fees: Money::ZERO,
            entry_slip: 0.0,
            exit_slip: 0.0,
        }
    }

    fn revalue(p: &mut Position) {
        p.unrealized = Money::notional(p.last_px, p.qty) - p.cost;
    }

    fn trade(id: TradeId, p: &Position, b: &Book, fill: &Fill, exit_reason: ExitReason) -> Trade {
        let q = b.entry_qty.max(1) as f64;
        let entry_px = b.entry_value.dollars() / q;
        let exit_px = b.exit_value.dollars() / (b.exit_qty.max(1) as f64);
        let gross = b.exit_value - b.entry_value;
        let net = gross - b.fees;
        let r1 = b
            .meta
            .r_per_share
            .or_else(|| b.meta.stop_px.map(|s| entry_px - s))
            .filter(|r| r.is_finite() && *r > 0.0);
        let in_r = |x: f64| r1.map_or(0.0, |r| x / r);
        Trade {
            id,
            plan: b.meta.plan,
            symbol: p.symbol,
            strategy: b.meta.strategy.clone(),
            bucket: b.meta.bucket,
            thesis: b.meta.thesis,
            regime: b.meta.regime,
            entry_ts: p.opened,
            exit_ts: fill.ts,
            qty: b.entry_qty,
            entry_px,
            exit_px,
            gross,
            fees: b.fees,
            net,
            r: in_r(net.dollars() / q),
            mae_r: in_r(entry_px - p.mae_px),
            mfe_r: in_r(p.mfe_px - entry_px),
            slip_entry_bps: b.entry_slip / q,
            slip_exit_bps: b.exit_slip / (b.exit_qty.max(1) as f64),
            exit_reason,
            p_target: b.meta.p_target,
            hit_target: exit_reason == ExitReason::Target,
            hold_min: fill.ts.minutes_since(p.opened).clamp(0, i64::from(u32::MAX)) as u32,
        }
    }

    /// Marks `symbol` at `px`: last price, best and worst price seen, unrealised result.
    /// Ignored for a symbol without a position or a non-finite or non-positive price.
    pub fn mark(&mut self, symbol: SymbolId, px: f64) {
        if !px.is_finite() || px <= 0.0 {
            return;
        }
        if let Ok(i) = self.find(symbol) {
            let p = &mut self.positions[i];
            p.last_px = px;
            p.mfe_px = p.mfe_px.max(px);
            p.mae_px = p.mae_px.min(px);
            Self::revalue(p);
        }
    }

    /// Sets (or clears) the stop of the position in `symbol`.
    pub fn set_stop(&mut self, symbol: SymbolId, stop_px: Option<f64>) {
        if let Ok(i) = self.find(symbol) {
            self.positions[i].stop_px = stop_px;
        }
    }

    /// Market value `Σ qty × last_px` (each rounded with `Money::notional`), micro-dollars.
    pub fn market_value(&self) -> Money {
        self.positions
            .iter()
            .map(|p| Money::notional(p.last_px, p.qty))
            .sum()
    }
}

/// Open risk of a position: `max(0, cost − qty × stop)`; the whole cost basis when there is no stop.
pub fn position_risk(p: &Position) -> Money {
    match p.stop_px {
        Some(s) if s.is_finite() => {
            let r = p.cost - Money::notional(s, p.qty);
            if r.is_negative() { Money::ZERO } else { r }
        }
        _ => p.cost,
    }
}
