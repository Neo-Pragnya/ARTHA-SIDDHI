//! Addressed random streams: [`RngKey`] names a stream, [`rng_for`] opens it.
//!
//! The derivation is [`artha_core::rng`], the same one the synthetic market uses: `SHA-256(seed ‖ tag ‖ a ‖ b)`
//! with fixed-width little-endian fields (`u64`, `u32`, `u64`, `u64`) seeds a `ChaCha8Rng`. Tags are the
//! constants in [`artha_core::rng::tag`]. A stream depends only on its key, so results do not depend on
//! evaluation order.

use artha_core::ids::SymbolId;
use artha_core::rng::{stream_rng, stream_seed, tag};
use artha_core::time::Ts;
use rand_chacha::ChaCha8Rng;

pub use artha_core::rng::hash_tag;

/// The address of a random stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RngKey {
    /// Run seed.
    pub seed: u64,
    /// Stream tag, one of [`artha_core::rng::tag`] (e.g. `tag::OUTCOME`).
    pub tag: u32,
    /// First address component.
    pub a: u64,
    /// Second address component.
    pub b: u64,
}

impl RngKey {
    /// A key from its four parts.
    pub const fn new(seed: u64, tag: u32, a: u64, b: u64) -> Self {
        Self { seed, tag, a, b }
    }

    /// The outcome-simulation stream of docs/07 §6.2: `rng(seed, OUTCOME, symbol, as_of ⊕ strategy_hash)`.
    ///
    /// `as_of` enters as its epoch milliseconds; `strategy_hash` is e.g. [`hash_tag`] of the strategy id and version.
    pub fn outcome(seed: u64, symbol: SymbolId, as_of: Ts, strategy_hash: u64) -> Self {
        Self::new(
            seed,
            tag::OUTCOME,
            u64::from(symbol.0),
            (as_of.0 as u64) ^ strategy_hash,
        )
    }

    /// The 32-byte ChaCha seed of this key.
    pub fn seed_bytes(&self) -> [u8; 32] {
        stream_seed(self.seed, self.tag, self.a, self.b)
    }
}

/// The generator of an addressed stream.
pub fn rng_for(key: &RngKey) -> ChaCha8Rng {
    stream_rng(key.seed, key.tag, key.a, key.b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::Rng;

    #[test]
    fn same_key_same_stream_and_keys_differ() {
        let k = RngKey::new(7, tag::OUTCOME, 3, 99);
        let mut r1 = rng_for(&k);
        let mut r2 = rng_for(&k);
        let a: Vec<u64> = (0..8).map(|_| r1.next_u64()).collect();
        let b: Vec<u64> = (0..8).map(|_| r2.next_u64()).collect();
        assert_eq!(a, b);
        for other in [
            RngKey::new(8, tag::OUTCOME, 3, 99),
            RngKey::new(7, tag::TEST, 3, 99),
            RngKey::new(7, tag::OUTCOME, 4, 99),
            RngKey::new(7, tag::OUTCOME, 3, 98),
        ] {
            assert_ne!(rng_for(&other).next_u64(), a[0]);
        }
    }

    #[test]
    fn seed_bytes_match_the_core_derivation() {
        let k = RngKey::new(1, tag::PATH, 2, 3);
        assert_eq!(k.seed_bytes(), stream_seed(1, tag::PATH, 2, 3));
    }

    #[test]
    fn outcome_key_mixes_strategy() {
        let a = RngKey::outcome(1, SymbolId(5), Ts(1000), hash_tag("orb_long@1"));
        let b = RngKey::outcome(1, SymbolId(5), Ts(1000), hash_tag("vwap_reclaim@1"));
        assert_ne!(a, b);
        assert_eq!(a.a, 5);
        assert_eq!(a.tag, tag::OUTCOME);
    }
}
