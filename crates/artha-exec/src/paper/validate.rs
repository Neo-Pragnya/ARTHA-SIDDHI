//! Validation of an intent at submission (docs/10 §2).

use super::PaperBroker;
use crate::broker::Broker;
use artha_core::ids::{OrderId, SymbolId};
use artha_core::money::tick_size;
use artha_core::order::{OrderIntent, OrderKind, OrderSide, OrderStatus};
use artha_core::run::Environment;
use std::collections::BTreeMap;

/// What submission decides about an intent.
pub(super) enum Admit {
    /// Valid; the order starts `New`.
    Accept,
    /// Invalid; the order is `Rejected` with this reason.
    Reject(String),
    /// A bracket child: its parent order, the parent's filled quantity and, if the parent is
    /// terminal, its state.
    Child { parent: OrderId, filled: i64, terminal: Option<OrderStatus> },
}

/// True when `px` is finite, positive and a whole number of its ticks.
pub(super) fn tick_aligned(px: f64) -> bool {
    if !px.is_finite() || px <= 0.0 {
        return false;
    }
    let ticks = px / tick_size(px);
    (ticks - ticks.round()).abs() < 1e-6
}

impl PaperBroker {
    pub(super) fn admit(&self, it: &OrderIntent) -> Admit {
        match self.check(it) {
            Err(reason) => Admit::Reject(reason),
            Ok(()) => match it.parent {
                Some(pi) => match self.by_intent.get(&pi).and_then(|id| self.order(*id)) {
                    None => Admit::Reject(format!("unknown parent intent {pi}")),
                    Some(p) => Admit::Child {
                        parent: p.id,
                        filled: p.filled_qty,
                        terminal: p.status.is_terminal().then_some(p.status),
                    },
                },
                None => {
                    if it.side == OrderSide::Sell {
                        let free = self.position(it.symbol) - self.working_sells(it.symbol);
                        if it.qty > free {
                            return Admit::Reject(format!("sell {} exceeds position less working sells {free}", it.qty));
                        }
                    }
                    Admit::Accept
                }
            },
        }
    }

    fn check(&self, it: &OrderIntent) -> Result<(), String> {
        if it.env == Environment::Live {
            return Err("live environment refused".into());
        }
        if it.qty <= 0 {
            return Err("quantity must be positive".into());
        }
        let prices: Vec<f64> = match (&it.kind, it.side) {
            (OrderKind::Market, _) => vec![],
            (OrderKind::Limit { px }, _) => vec![*px],
            (OrderKind::Stop { px }, OrderSide::Sell) => vec![*px],
            (OrderKind::StopLimit { stop, limit }, OrderSide::Buy) => {
                if stop > limit {
                    return Err("stop-limit trigger above its limit".into());
                }
                vec![*stop, *limit]
            }
            (OrderKind::Stop { .. }, OrderSide::Buy) => return Err("buy stop not supported in Phase 1".into()),
            (OrderKind::StopLimit { .. }, OrderSide::Sell) => {
                return Err("sell stop-limit not supported in Phase 1".into());
            }
        };
        if let Some(px) = prices.iter().find(|p| !tick_aligned(**p)) {
            return Err(format!("price {px} not positive and tick-aligned"));
        }
        Ok(())
    }

    /// Remaining quantity of working sells in `symbol`; an OCO group counts once (its largest).
    fn working_sells(&self, symbol: SymbolId) -> i64 {
        let mut groups: BTreeMap<u64, i64> = BTreeMap::new();
        let mut total = 0;
        for o in &self.live {
            let working = matches!(o.status, OrderStatus::New | OrderStatus::PartiallyFilled);
            if !working || o.intent.symbol != symbol || o.intent.side != OrderSide::Sell {
                continue;
            }
            let rem = o.intent.qty - o.filled_qty;
            match o.intent.oco {
                Some(g) => {
                    let e = groups.entry(g).or_insert(0);
                    *e = (*e).max(rem);
                }
                None => total += rem,
            }
        }
        total + groups.values().sum::<i64>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_alignment() {
        assert!(tick_aligned(10.01));
        assert!(tick_aligned(0.1234));
        assert!(!tick_aligned(10.005));
        assert!(!tick_aligned(0.12345));
        assert!(!tick_aligned(0.0));
        assert!(!tick_aligned(f64::NAN));
    }
}
