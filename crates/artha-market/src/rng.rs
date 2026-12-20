//! Addressed random streams (docs/05 §9) and the few distributions the generator draws from.
//!
//! `stream_rng(seed, stream, a, b)` is a `ChaCha8Rng` whose 32-byte seed is
//! `SHA-256(seed ‖ stream tag ‖ a ‖ b)`, each field as fixed-width little-endian bytes
//! (`u64`, `u32`, `u64`, `u64`). A draw therefore depends only on its address, never on how many
//! draws other parts of the generator made before it.

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rand_distr::{Distribution, StandardNormal, StudentT};
use sha2::{Digest, Sha256};

/// The generator's random streams and what each is keyed by (docs/05 §9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stream {
    /// Symbol attributes; key `(0, 0)`.
    Universe,
    /// Regime transition, factor day type and profile, `ξ_d`, market gap; key `(day, 0)`.
    Regime,
    /// Factor minute shocks; key `(day, factor index)` with 0 = market, 1–11 = sectors.
    Factor,
    /// Episode transition, day type, profile knots, `ξ_i,d`, gap, volume shock, catalyst; key `(symbol, day)`.
    Skeleton,
    /// Minute shocks, jumps, volume noise, no-trade draws, quote sizes; key `(symbol, day)`.
    Path,
    /// Provider-boundary data faults of the `data_faults` script; key `(day, minute index)`.
    Faults,
}

impl Stream {
    /// Stable tag hashed into the stream address.
    pub const fn tag(self) -> u32 {
        match self {
            Self::Universe => 1,
            Self::Regime => 2,
            Self::Factor => 3,
            Self::Skeleton => 4,
            Self::Path => 5,
            Self::Faults => 6,
        }
    }
}

/// The 32-byte ChaCha seed of the stream addressed by `(seed, stream, a, b)`.
pub fn stream_seed(seed: u64, stream: Stream, a: u64, b: u64) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(seed.to_le_bytes());
    h.update(stream.tag().to_le_bytes());
    h.update(a.to_le_bytes());
    h.update(b.to_le_bytes());
    let out = h.finalize();
    let mut key = [0u8; 32];
    key.copy_from_slice(&out);
    key
}

/// A random source seeded from its address; see the module documentation.
pub struct Draw {
    rng: ChaCha8Rng,
    t5: StudentT<f64>,
    t6: StudentT<f64>,
}

/// Scale that turns a Student-t(5) draw into a unit-variance draw: `√((ν−2)/ν)`.
const T5_SCALE: f64 = 0.774_596_669_241_483_4; // sqrt(3/5)
/// Scale that turns a Student-t(6) draw into a unit-variance draw: `√((ν−2)/ν)`.
const T6_SCALE: f64 = 0.816_496_580_927_726; // sqrt(4/6)

impl Draw {
    /// The stream addressed by `(seed, stream, a, b)`.
    pub fn new(seed: u64, stream: Stream, a: u64, b: u64) -> Self {
        Self {
            rng: ChaCha8Rng::from_seed(stream_seed(seed, stream, a, b)),
            // Invariant: ν = 5 and ν = 6 are valid degrees of freedom, so construction cannot fail.
            t5: StudentT::new(5.0).unwrap_or_else(|_| unreachable!()),
            t6: StudentT::new(6.0).unwrap_or_else(|_| unreachable!()),
        }
    }

    /// Uniform on `[0, 1)`.
    #[inline]
    pub fn unit(&mut self) -> f64 {
        self.rng.random::<f64>()
    }

    /// Uniform on `[lo, hi)`.
    #[inline]
    pub fn uniform(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    /// Log-uniform on `[lo, hi)` (both positive).
    pub fn log_uniform(&mut self, lo: f64, hi: f64) -> f64 {
        (lo.ln() + (hi.ln() - lo.ln()) * self.unit()).exp()
    }

    /// Uniform integer on `[lo, hi]` inclusive.
    pub fn int_inclusive(&mut self, lo: u32, hi: u32) -> u32 {
        self.rng.random_range(lo..=hi)
    }

    /// True with probability `p`.
    #[inline]
    pub fn bernoulli(&mut self, p: f64) -> bool {
        self.unit() < p
    }

    /// Standard normal draw.
    #[inline]
    pub fn normal(&mut self) -> f64 {
        StandardNormal.sample(&mut self.rng)
    }

    /// Unit-variance Student-t(5) draw: `t₅ · √(3/5)`.
    #[inline]
    pub fn t5_unit(&mut self) -> f64 {
        self.t5.sample(&mut self.rng) * T5_SCALE
    }

    /// Unit-variance Student-t(6) draw: `t₆ · √(4/6)`.
    #[inline]
    pub fn t6_unit(&mut self) -> f64 {
        self.t6.sample(&mut self.rng) * T6_SCALE
    }

    /// Geometric number of trials until the first success (≥ 1) with the given mean.
    pub fn geometric_mean(&mut self, mean: f64) -> u32 {
        let p = 1.0 / mean.max(1.0);
        if p >= 1.0 {
            return 1;
        }
        let u = 1.0 - self.unit(); // (0, 1]
        let k = (u.ln() / (1.0 - p).ln()).floor() + 1.0;
        k.clamp(1.0, 10_000.0) as u32
    }

    /// Poisson count with mean `lambda` (Knuth's method; `lambda` is small here).
    pub fn poisson(&mut self, lambda: f64) -> u32 {
        if lambda <= 0.0 {
            return 0;
        }
        let limit = (-lambda).exp();
        let mut k = 0u32;
        let mut p = self.unit();
        while p > limit && k < 64 {
            k += 1;
            p *= self.unit();
        }
        k
    }

    /// Index drawn with probability proportional to `weights` (non-negative, not all zero).
    pub fn pick(&mut self, weights: &[f64]) -> usize {
        let total: f64 = weights.iter().sum();
        let mut x = self.unit() * total;
        for (i, w) in weights.iter().enumerate() {
            if x < *w {
                return i;
            }
            x -= w;
        }
        weights.iter().rposition(|w| *w > 0.0).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_address_same_draws_and_different_address_differs() {
        let mut a = Draw::new(7, Stream::Path, 3, 11);
        let mut b = Draw::new(7, Stream::Path, 3, 11);
        let xa: Vec<f64> = (0..8).map(|_| a.unit()).collect();
        let xb: Vec<f64> = (0..8).map(|_| b.unit()).collect();
        assert_eq!(xa, xb);
        for (s, st, x, y) in [
            (8, Stream::Path, 3, 11),
            (7, Stream::Skeleton, 3, 11),
            (7, Stream::Path, 4, 11),
            (7, Stream::Path, 3, 12),
        ] {
            let mut c = Draw::new(s, st, x, y);
            let xc: Vec<f64> = (0..8).map(|_| c.unit()).collect();
            assert_ne!(xa, xc);
        }
    }

    #[test]
    fn seed_layout_is_fixed_width_little_endian() {
        let mut h = Sha256::new();
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1u64.to_le_bytes());
        bytes.extend_from_slice(&5u32.to_le_bytes());
        bytes.extend_from_slice(&2u64.to_le_bytes());
        bytes.extend_from_slice(&3u64.to_le_bytes());
        h.update(&bytes);
        let expect: [u8; 32] = h.finalize().into();
        assert_eq!(stream_seed(1, Stream::Path, 2, 3), expect);
    }

    #[test]
    fn unit_variance_student_t() {
        let mut d = Draw::new(1, Stream::Path, 0, 0);
        let n = 200_000;
        let (mut s5, mut s6) = (0.0, 0.0);
        for _ in 0..n {
            s5 += d.t5_unit().powi(2);
            s6 += d.t6_unit().powi(2);
        }
        let (v5, v6) = (s5 / f64::from(n), s6 / f64::from(n));
        // Variance of t(5) has a heavy-tailed estimator; 10% is ample at this sample size.
        assert!((v5 - 1.0).abs() < 0.1, "t5 variance {v5}");
        assert!((v6 - 1.0).abs() < 0.06, "t6 variance {v6}");
    }

    #[test]
    fn small_distributions() {
        let mut d = Draw::new(2, Stream::Skeleton, 0, 0);
        let n = 50_000;
        let geo: f64 = (0..n).map(|_| f64::from(d.geometric_mean(12.0))).sum::<f64>() / f64::from(n);
        assert!((geo - 12.0).abs() < 0.4, "geometric mean {geo}");
        let poi: f64 = (0..n).map(|_| f64::from(d.poisson(0.8))).sum::<f64>() / f64::from(n);
        assert!((poi - 0.8).abs() < 0.03, "poisson mean {poi}");
        let mut counts = [0u32; 3];
        for _ in 0..n {
            counts[d.pick(&[0.2, 0.0, 0.8])] += 1;
        }
        assert_eq!(counts[1], 0);
        assert!((f64::from(counts[0]) / f64::from(n) - 0.2).abs() < 0.01);
        for _ in 0..1000 {
            let x = d.int_inclusive(3, 9);
            assert!((3..=9).contains(&x));
        }
    }
}
