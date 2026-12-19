//! Identifiers: the symbol index, the run id and per-run sequence numbers (docs/03 §2).

use serde::{Deserialize, Serialize};
use std::fmt;

/// Dense index of a symbol in the run's universe; stable for the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(transparent)]
pub struct SymbolId(pub u32);

impl SymbolId {
    /// The index as `usize`, for indexing per-symbol vectors.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for SymbolId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Run identifier: `"run_"` followed by 12 base32 characters; assigned by the shell, never by the kernel.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(transparent)]
pub struct RunId(pub String);

impl RunId {
    /// Prefix of every run id.
    pub const PREFIX: &'static str = "run_";

    /// Wraps a string without checking its format.
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }

    /// Builds the id `run_` + the 12 lowest-order base32 (RFC 4648 lower case) digits of `n`.
    pub fn from_u64(n: u64) -> Self {
        const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
        let mut digits = [b'a'; 12];
        let mut x = n;
        for d in digits.iter_mut().rev() {
            *d = ALPHABET[(x & 31) as usize];
            x >>= 5;
        }
        let tail: String = digits.iter().map(|&b| b as char).collect();
        Self(format!("{}{tail}", Self::PREFIX))
    }

    /// True when the id has the documented shape (`run_` + 12 base32 characters).
    pub fn is_well_formed(&self) -> bool {
        self.0.strip_prefix(Self::PREFIX).is_some_and(|rest| {
            rest.len() == 12
                && rest
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b))
        })
    }

    /// The id as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RunId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

macro_rules! seq_id {
    ($(#[$doc:meta])* pub struct $name:ident;) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
        #[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
        #[serde(transparent)]
        pub struct $name(pub u64);

        impl $name {
            /// The identifier that follows this one.
            #[must_use]
            pub fn next(self) -> Self {
                Self(self.0 + 1)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

seq_id! {
    /// Per-run sequence number of a trade plan, starting at 1.
    pub struct PlanId;
}
seq_id! {
    /// Per-run sequence number of a risk decision, starting at 1.
    pub struct DecisionId;
}
seq_id! {
    /// Per-run sequence number of an order intent, starting at 1.
    pub struct IntentId;
}
seq_id! {
    /// Per-run sequence number of an order, starting at 1.
    pub struct OrderId;
}
seq_id! {
    /// Per-run sequence number of a fill, starting at 1.
    pub struct FillId;
}
seq_id! {
    /// Per-run sequence number of a closed trade, starting at 1.
    pub struct TradeId;
}
seq_id! {
    /// Position of an output event in the run's stream, starting at 1.
    pub struct EventSeq;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_id_shape() {
        let id = RunId::from_u64(12345);
        assert!(id.is_well_formed(), "{id}");
        assert_eq!(id.as_str().len(), 16);
        assert!(!RunId::new("run_ABC").is_well_formed());
        assert_ne!(RunId::from_u64(1), RunId::from_u64(2));
    }

    #[test]
    fn ids_serialise_as_numbers() {
        assert_eq!(serde_json::to_string(&PlanId(7)).unwrap(), "7");
        assert_eq!(serde_json::to_string(&SymbolId(3)).unwrap(), "3");
        assert_eq!(serde_json::to_string(&RunId::new("run_x")).unwrap(), "\"run_x\"");
        let back: OrderId = serde_json::from_str("42").unwrap();
        assert_eq!(back, OrderId(42));
        assert_eq!(OrderId(1).next(), OrderId(2));
    }
}
