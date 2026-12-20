//! Addressed random streams: `rng(seed, tag, a, b)` is a `ChaCha8Rng` keyed by `SHA-256(seed ‖ tag ‖ a ‖ b)`.
//!
//! The same scheme as the synthetic market (docs/05 §9). Byte layout: `seed` as 8 little-endian bytes, the tag's
//! UTF-8 bytes, then `a` and `b` as 8 little-endian bytes each. Because every field but the tag has a fixed width
//! and the tag sits between fixed-width fields, the encoding is unambiguous. A stream depends only on its key, so
//! results do not depend on evaluation order.

use artha_core::ids::SymbolId;
use artha_core::time::Ts;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use sha2::{Digest, Sha256};

/// The address of a random stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RngKey {
    /// Run seed.
    pub seed: u64,
    /// Stream name, e.g. `"outcome"`.
    pub tag: &'static str,
    /// First address component.
    pub a: u64,
    /// Second address component.
    pub b: u64,
}

impl RngKey {
    /// A key from its four parts.
    pub const fn new(seed: u64, tag: &'static str, a: u64, b: u64) -> Self {
        Self { seed, tag, a, b }
    }

    /// The outcome-simulation stream of docs/07 §6.2: `rng(seed, "outcome", symbol, as_of ⊕ strategy_hash)`.
    ///
    /// `as_of` enters as its epoch milliseconds; `strategy_hash` is e.g. [`hash_tag`] of the strategy id and version.
    pub fn outcome(seed: u64, symbol: SymbolId, as_of: Ts, strategy_hash: u64) -> Self {
        Self::new(
            seed,
            "outcome",
            u64::from(symbol.0),
            (as_of.0 as u64) ^ strategy_hash,
        )
    }

    /// The 32-byte ChaCha seed of this key.
    pub fn seed_bytes(&self) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(self.seed.to_le_bytes());
        h.update(self.tag.as_bytes());
        h.update(self.a.to_le_bytes());
        h.update(self.b.to_le_bytes());
        h.finalize().into()
    }
}

/// The generator of an addressed stream.
pub fn rng_for(key: &RngKey) -> ChaCha8Rng {
    ChaCha8Rng::from_seed(key.seed_bytes())
}

/// A stable 64-bit hash of a string (the first 8 bytes of its SHA-256, little-endian), e.g. for `"orb_long@1"`.
pub fn hash_tag(s: &str) -> u64 {
    let d: [u8; 32] = Sha256::digest(s.as_bytes()).into();
    let mut b = [0u8; 8];
    b.copy_from_slice(&d[..8]);
    u64::from_le_bytes(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::Rng;

    #[test]
    fn same_key_same_stream_and_keys_differ() {
        let k = RngKey::new(7, "outcome", 3, 99);
        let mut r1 = rng_for(&k);
        let mut r2 = rng_for(&k);
        let a: Vec<u64> = (0..8).map(|_| r1.next_u64()).collect();
        let b: Vec<u64> = (0..8).map(|_| r2.next_u64()).collect();
        assert_eq!(a, b);
        for other in [
            RngKey::new(8, "outcome", 3, 99),
            RngKey::new(7, "outcomf", 3, 99),
            RngKey::new(7, "outcome", 4, 99),
            RngKey::new(7, "outcome", 3, 98),
        ] {
            assert_ne!(rng_for(&other).next_u64(), a[0]);
        }
    }

    #[test]
    fn seed_bytes_are_sha256_of_layout() {
        let k = RngKey::new(1, "x", 2, 3);
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1u64.to_le_bytes());
        bytes.extend_from_slice(b"x");
        bytes.extend_from_slice(&2u64.to_le_bytes());
        bytes.extend_from_slice(&3u64.to_le_bytes());
        let want: [u8; 32] = Sha256::digest(&bytes).into();
        assert_eq!(k.seed_bytes(), want);
    }

    #[test]
    fn outcome_key_mixes_strategy() {
        let a = RngKey::outcome(1, SymbolId(5), Ts(1000), hash_tag("orb_long@1"));
        let b = RngKey::outcome(1, SymbolId(5), Ts(1000), hash_tag("vwap_reclaim@1"));
        assert_ne!(a, b);
        assert_eq!(a.a, 5);
    }
}
