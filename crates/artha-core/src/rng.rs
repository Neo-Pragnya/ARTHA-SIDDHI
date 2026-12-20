//! Addressed random streams shared by the synthetic market and the models (docs/05 §9, docs/07 §6.2).
//!
//! The stream addressed by `(seed, tag, a, b)` is a `ChaCha8Rng` whose 32-byte seed is
//! `SHA-256(seed ‖ tag ‖ a ‖ b)`, each field as fixed-width little-endian bytes (`u64`, `u32`, `u64`, `u64`).
//! A draw therefore depends only on its address, never on how many draws other code made before it.
//! Tags are the constants in [`tag`]; a tag value, once used, never changes meaning.

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;
use sha2::{Digest, Sha256};

/// Stream tags. Values are part of every seeded result: never renumber one.
pub mod tag {
    /// Synthetic market: symbol attributes; key `(0, 0)`.
    pub const UNIVERSE: u32 = 1;
    /// Synthetic market: regime transition, factor day type and profile, market gap; key `(day, 0)`.
    pub const REGIME: u32 = 2;
    /// Synthetic market: factor minute shocks; key `(day, factor index)`.
    pub const FACTOR: u32 = 3;
    /// Synthetic market: per-symbol day skeleton; key `(symbol, day)`.
    pub const SKELETON: u32 = 4;
    /// Synthetic market: per-symbol minute path; key `(symbol, day)`.
    pub const PATH: u32 = 5;
    /// Synthetic market: provider-boundary data faults; key `(day, minute index)`.
    pub const FAULTS: u32 = 6;
    /// Plan outcome simulation (docs/07 §6.2); key `(symbol, as_of_ms ⊕ strategy_hash)`.
    pub const OUTCOME: u32 = 7;
    /// First tag reserved for tests; a test uses `TEST + k` for its own streams.
    pub const TEST: u32 = 1000;
}

/// The 32-byte ChaCha seed of the stream addressed by `(seed, tag, a, b)`; see the module documentation.
pub fn stream_seed(seed: u64, tag: u32, a: u64, b: u64) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(seed.to_le_bytes());
    h.update(tag.to_le_bytes());
    h.update(a.to_le_bytes());
    h.update(b.to_le_bytes());
    h.finalize().into()
}

/// The generator of the stream addressed by `(seed, tag, a, b)`.
pub fn stream_rng(seed: u64, tag: u32, a: u64, b: u64) -> ChaCha8Rng {
    ChaCha8Rng::from_seed(stream_seed(seed, tag, a, b))
}

/// A stable 64-bit hash of a string: the first 8 bytes of its SHA-256, little-endian (e.g. of `"orb_long@1"`).
pub fn hash_tag(s: &str) -> u64 {
    let d: [u8; 32] = Sha256::digest(s.as_bytes()).into();
    let mut b = [0u8; 8];
    b.copy_from_slice(&d[..8]);
    u64::from_le_bytes(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_chacha::rand_core::Rng;

    #[test]
    fn seed_layout_is_fixed_width_little_endian() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1u64.to_le_bytes());
        bytes.extend_from_slice(&5u32.to_le_bytes());
        bytes.extend_from_slice(&2u64.to_le_bytes());
        bytes.extend_from_slice(&3u64.to_le_bytes());
        let want: [u8; 32] = Sha256::digest(&bytes).into();
        assert_eq!(stream_seed(1, tag::PATH, 2, 3), want);
    }

    #[test]
    fn same_address_same_stream_and_addresses_differ() {
        let a: Vec<u64> = {
            let mut r = stream_rng(7, tag::PATH, 3, 11);
            (0..8).map(|_| r.next_u64()).collect()
        };
        let mut again = stream_rng(7, tag::PATH, 3, 11);
        assert!(a.iter().all(|x| *x == again.next_u64()));
        for (s, t, x, y) in [
            (8, tag::PATH, 3, 11),
            (7, tag::SKELETON, 3, 11),
            (7, tag::PATH, 4, 11),
            (7, tag::PATH, 3, 12),
        ] {
            assert_ne!(stream_rng(s, t, x, y).next_u64(), a[0]);
        }
    }

    #[test]
    fn hash_tag_is_stable() {
        assert_eq!(hash_tag("orb_long@1"), hash_tag("orb_long@1"));
        assert_ne!(hash_tag("orb_long@1"), hash_tag("orb_long@2"));
    }
}
