//! Errors of the ledger and the portfolio book.

use artha_core::CoreError;
use artha_core::ids::{IntentId, SymbolId};
use artha_core::money::Money;
use thiserror::Error;

/// A ledger operation that was refused; the ledger is unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LedgerError {
    /// The reservation would make `reserved > settled`.
    #[error("insufficient cash: need {need}, available {available}")]
    InsufficientCash {
        /// Amount asked for.
        need: Money,
        /// `settled − reserved` before the request.
        available: Money,
    },
    /// A reservation for this order already exists.
    #[error("order {0:?} already holds a reservation")]
    DuplicateReservation(IntentId),
    /// The amount is zero or negative.
    #[error("reservation amount must be positive, got {0}")]
    NonPositive(Money),
}

/// A portfolio operation that was refused; the portfolio is unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PortfolioError {
    /// The ledger refused the operation.
    #[error(transparent)]
    Ledger(#[from] LedgerError),
    /// A sell larger than the position (Phase 1 is long only).
    #[error("sell of {qty} shares of {symbol:?} exceeds the position of {held}")]
    Oversell {
        /// Symbol.
        symbol: SymbolId,
        /// Shares sold.
        qty: i64,
        /// Shares held.
        held: i64,
    },
    /// A buy fill for an order that was never accepted as an entry.
    #[error("buy fill for unknown entry order {0:?}")]
    UnknownEntry(IntentId),
    /// The entry order is not a buy with a positive quantity.
    #[error("entry order {0:?} must be a buy with positive quantity")]
    InvalidEntry(IntentId),
    /// A fill with a non-positive quantity or a non-finite or non-positive price.
    #[error("invalid fill: {0}")]
    InvalidFill(String),
}

impl From<LedgerError> for CoreError {
    fn from(e: LedgerError) -> Self {
        CoreError::InvalidInput(e.to_string())
    }
}

impl From<PortfolioError> for CoreError {
    fn from(e: PortfolioError) -> Self {
        CoreError::InvalidInput(e.to_string())
    }
}
