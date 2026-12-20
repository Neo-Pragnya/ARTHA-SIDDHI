//! Fast Student-t shocks for integer degrees of freedom: an inverse-CDF table built once per `ν` from the
//! closed-form distribution function, cubic Hermite interpolation inside a cell, and exact inversion in the two
//! extreme cells.
//!
//! The simulation draws one shock per pair and minute (up to ~800,000 per estimate). The polar method costs about
//! 20 ns a draw on the development machine; a table lookup costs a 32-bit uniform and one interpolation. Inside a
//! cell the quantile is interpolated by a cubic Hermite polynomial with the exact slopes `Q′ = 1/density` ; in the 16 outer
//! cells on each side the value is refined by two Newton steps, and the first and last cell (probability 1/4096
//! each) are inverted exactly, so the tails keep their polynomial decay. Measured error in `t` for ν = 5: below
//! 1e-8 for `u ∈ [0.01, 0.99]` and below 1e-6 elsewhere (see the test), far below the Monte Carlo error. The table depends only on `ν` and is cached for the process.

use std::f64::consts::PI;
use std::sync::OnceLock;

/// Cells of the inverse-CDF table.
const CELLS: usize = 4096;
/// Outer cells on each side where the interpolated value is refined by Newton steps (probability 2·16/4096).
const REFINE_CELLS: usize = 16;
/// Smallest and largest `ν` served by tables.
pub(crate) const TABLE_NU: (u32, u32) = (3, 30);

static TABLES: [OnceLock<TTable>; (TABLE_NU.1 - TABLE_NU.0 + 1) as usize] =
    [const { OnceLock::new() }; (TABLE_NU.1 - TABLE_NU.0 + 1) as usize];

/// The quantile table of the standard t(ν).
pub(crate) struct TTable {
    nu: u32,
    /// `q[k] = Q(k / CELLS)` for `k = 0..=CELLS` (`q[0]`, `q[CELLS]` unused).
    q: Vec<f64>,
    /// `dq[k] = Q′(k / CELLS)·h = h / density(q[k])`, `h = 1/CELLS`.
    dq: Vec<f64>,
}

/// `A(t | ν) = P(|T| ≤ t)` for integer `ν ≥ 1`, `t ≥ 0` (Abramowitz and Stegun 26.7.3–4).
fn a_two_sided(t: f64, nu: u32) -> f64 {
    // θ = atan(x) with x = t/√ν, so cosθ = 1/√(1 + x²) and sinθ = x·cosθ. Computed without sin/cos: an
    // optimised build fuses `sin_cos` into a platform call whose last bits differ from the separate functions,
    // which made debug and release runs disagree.
    let x = t / f64::from(nu).sqrt();
    let c = 1.0 / (1.0 + x * x).sqrt();
    let s = x * c;
    let c2 = c * c;
    if nu % 2 == 1 {
        let th = x.atan();
        if nu == 1 {
            return 2.0 * th / PI;
        }
        // (2/π)[θ + sinθ·(cosθ + (2/3)cos³θ + … + (2·4…(ν−3))/(1·3…(ν−2))·cos^{ν−2}θ)]
        let mut term = c;
        let mut sum = c;
        let mut k = 2;
        while k + 1 < nu {
            term *= c2 * f64::from(k) / f64::from(k + 1);
            sum += term;
            k += 2;
        }
        2.0 / PI * (th + s * sum)
    } else {
        // sinθ·[1 + (1/2)cos²θ + (1·3)/(2·4)cos⁴θ + … + (1·3…(ν−3))/(2·4…(ν−2))·cos^{ν−2}θ]
        let mut term = 1.0;
        let mut sum = 1.0;
        let mut k = 1;
        while k + 1 < nu {
            term *= c2 * f64::from(k) / f64::from(k + 1);
            sum += term;
            k += 2;
        }
        s * sum
    }
}

/// Density normaliser `1/(√ν·B(1/2, ν/2))` for integer `ν`.
fn density_const(nu: u32) -> f64 {
    // B(1/2, m+1) = B(1/2, m)·m/(m + 1/2), from B(1/2, 1/2) = π or B(1/2, 1) = 2
    let (mut m, mut beta) = if nu % 2 == 1 { (0.5, PI) } else { (1.0, 2.0) };
    while (2.0 * m) < f64::from(nu) - 0.5 {
        beta *= m / (m + 0.5);
        m += 1.0;
    }
    1.0 / (f64::from(nu).sqrt() * beta)
}

/// Upper-tail quantile: the `t > 0` with `P(T > t) = p`, `0 < p ≤ 1/2`.
fn upper_quantile(p: f64, nu: u32) -> f64 {
    let c = density_const(nu);
    let nuf = f64::from(nu);
    let tail = |t: f64| 0.5 * (1.0 - a_two_sided(t, nu));
    // bracket
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    while tail(hi) > p {
        lo = hi;
        hi *= 2.0;
        if hi > 1e12 {
            break;
        }
    }
    let mut t = f64::midpoint(lo, hi);
    for _ in 0..100 {
        let f = tail(t) - p;
        if f > 0.0 {
            lo = t;
        } else {
            hi = t;
        }
        let dens = c * (1.0 + t * t / nuf).powf(-(nuf + 1.0) / 2.0);
        let mut next = t + f / dens; // d tail/dt = −density
        if !(next > lo && next < hi) {
            next = f64::midpoint(lo, hi);
        }
        if (next - t).abs() <= 1e-14 * t.max(1.0) {
            return next;
        }
        t = next;
    }
    t
}

/// The quantile `Q(u)` of the standard t(ν), `0 < u < 1`.
fn quantile(u: f64, nu: u32) -> f64 {
    if u < 0.5 {
        -upper_quantile(u, nu)
    } else if u > 0.5 {
        upper_quantile(1.0 - u, nu)
    } else {
        0.0
    }
}

impl TTable {
    fn build(nu: u32) -> Self {
        let c = density_const(nu);
        let nuf = f64::from(nu);
        let mut q = vec![0.0; CELLS + 1];
        let mut dq = vec![0.0; CELLS + 1];
        for k in 1..CELLS {
            let t = quantile(k as f64 / CELLS as f64, nu);
            q[k] = t;
            dq[k] = 1.0 / (CELLS as f64 * c * (1.0 + t * t / nuf).powf(-(nuf + 1.0) / 2.0));
        }
        Self { nu, q, dq }
    }

    /// The cached table for `ν`, or `None` outside 3..=30.
    pub(crate) fn get(nu: u32) -> Option<&'static TTable> {
        if !(TABLE_NU.0..=TABLE_NU.1).contains(&nu) {
            return None;
        }
        Some(TABLES[(nu - TABLE_NU.0) as usize].get_or_init(|| TTable::build(nu)))
    }

    /// The standard t(ν) value at uniform `u ∈ (0, 1)`.
    #[inline(always)] // measured with the conditional simulation (WP-47)
    #[allow(clippy::inline_always)]
    pub(crate) fn sample(&self, u: f64) -> f64 {
        let pos = u * CELLS as f64;
        let k = pos as usize;
        if k == 0 || k >= CELLS - 1 {
            return quantile(u, self.nu);
        }
        // cubic Hermite on the cell, with the exact slopes Q′ = 1/density at both nodes
        let f = pos - k as f64;
        let (q0, q1, d0, d1) = (self.q[k], self.q[k + 1], self.dq[k], self.dq[k + 1]);
        let f2 = f * f;
        let f3 = f2 * f;
        let t = (2.0 * f3 - 3.0 * f2 + 1.0) * q0
            + (f3 - 2.0 * f2 + f) * d0
            + (-2.0 * f3 + 3.0 * f2) * q1
            + (f3 - f2) * d1;
        if (REFINE_CELLS..CELLS - REFINE_CELLS).contains(&k) {
            t
        } else {
            self.refine(t, u)
        }
    }

    /// Two Newton steps on `F(t) = u` from a close start (used in the outer cells, where the quantile bends fast).
    fn refine(&self, mut t: f64, u: f64) -> f64 {
        let nuf = f64::from(self.nu);
        let c = density_const(self.nu);
        for _ in 0..2 {
            let a = a_two_sided(t.abs(), self.nu);
            let cdf = if t >= 0.0 {
                f64::midpoint(1.0, a)
            } else {
                0.5 * (1.0 - a)
            };
            let dens = c * (1.0 + t * t / nuf).powf(-(nuf + 1.0) / 2.0);
            t -= (cdf - u) / dens;
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cdf_known_values() {
        // t(5): P(T ≤ 2.015048) = 0.95, P(T ≤ 3.364930) = 0.99; t(4): P(T ≤ 2.131847) = 0.95
        assert!((f64::midpoint(1.0, a_two_sided(2.015_048, 5)) - 0.95).abs() < 1e-6);
        assert!((f64::midpoint(1.0, a_two_sided(3.364_930, 5)) - 0.99).abs() < 1e-6);
        assert!((f64::midpoint(1.0, a_two_sided(2.131_847, 4)) - 0.95).abs() < 1e-6);
        // Cauchy
        assert!((a_two_sided(1.0, 1) - 0.5).abs() < 1e-15);
        assert!((upper_quantile(0.05, 5) - 2.015_048).abs() < 1e-5);
        assert!((upper_quantile(0.025, 30) - 2.042_272).abs() < 1e-5);
        assert!((quantile(0.01, 5) + 3.364_930).abs() < 1e-5);
    }

    #[test]
    fn density_constant_integrates() {
        for nu in [3u32, 4, 5, 10, 30] {
            // the derivative of A/2 at 0 is the density at 0
            let h = 1e-6;
            let num = 0.5 * a_two_sided(h, nu) / h;
            assert!((num - density_const(nu)).abs() < 1e-6, "nu {nu}");
        }
    }

    /// Measured interpolation error: the worst absolute error in `t` over a fine grid, by region.
    #[test]
    fn table_interpolation_is_accurate() {
        let t = TTable::get(5).unwrap();
        let (mut worst_tail, mut worst_bulk) = (0.0f64, 0.0f64);
        for i in 1..20_000 {
            let u = f64::from(i) / 20_000.0;
            let err = (t.sample(u) - quantile(u, 5)).abs();
            if (0.01..=0.99).contains(&u) {
                worst_bulk = worst_bulk.max(err);
            } else {
                worst_tail = worst_tail.max(err);
            }
        }
        println!(
            "t(5) table: worst |error| {worst_bulk:.2e} for u in [0.01, 0.99], {worst_tail:.2e} outside"
        );
        assert!(worst_bulk < 1e-8);
        assert!(worst_tail < 1e-6);
        assert!(TTable::get(2).is_none() && TTable::get(31).is_none());
    }

    /// The table is bit-identical in every build profile: an optimised build used to fuse `sin_cos` into a
    /// platform call with different last bits, so debug and release runs gave different outputs.
    #[test]
    fn table_bits_are_pinned() {
        let t = TTable::build(5);
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for k in 1..CELLS {
            for w in [t.q[k].to_bits(), t.dq[k].to_bits()] {
                h = (h ^ w).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        assert_eq!(h, PINNED_T5);
    }
    /// FNV-1a over the bits of the ν = 5 table (measured on the development machine, debug and release).
    const PINNED_T5: u64 = 0xf638_9288_5041_e2da;
}
