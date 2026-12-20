//! Path simulation of a plan's barriers (docs/07 §6.2): antithetic pairs, Student-t shocks, seasonal volatility,
//! drift, and a Brownian-bridge check for touches inside a one-minute step.

use super::student_t::TTable;
use super::{OutcomeRequest, RawOutcome, Shocks};
use crate::error::ModelError;
use crate::stream::{RngKey, rng_for};
use artha_core::inference::OutcomeMethod;
use artha_core::plan::Side;
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use rand_distr::{Distribution, StandardNormal};

/// Bridge exponents above this are treated as "not touched" without a draw (`e^{−30} ≈ 9e-14`).
pub(crate) const BRIDGE_SKIP: f64 = 30.0;
/// Shocks drawn ahead per pair (unused ones are discarded when both paths have ended).
pub(crate) const SHOCK_CHUNK: usize = 16;

/// The addressed ChaCha8 stream, handing out 64-bit words or 32-bit halves.
///
/// ChaCha8 costs about 5 ns per 64-bit word on the development machine and dominates the simulation, so uniforms
/// for the bridge test and the polar method use 32-bit halves (resolution 2⁻³², far below the simulation's error).
pub(crate) struct Draws {
    rng: ChaCha8Rng,
    half: Option<u32>,
}

impl Draws {
    pub(crate) fn new(key: &RngKey) -> Self {
        Self {
            rng: rng_for(key),
            half: None,
        }
    }

    /// A uniform in `(0, 1)` from 32 bits.
    #[inline(always)] // measured: without it the conditional simulation does not inline the draws (WP-47)
    #[allow(clippy::inline_always)]
    pub(crate) fn unit(&mut self) -> f64 {
        const TO_UNIT: f64 = 1.0 / 4_294_967_296.0; // 2^-32
        let h = if let Some(h) = self.half.take() {
            h
        } else {
            let x = self.rng.next_u64();
            self.half = Some(x as u32);
            (x >> 32) as u32
        };
        (f64::from(h) + 0.5) * TO_UNIT
    }
}

/// Shock generator: unit-variance Student-t or standard normal.
pub(crate) enum Shock {
    /// Student-t with integer `ν` in 3..=30 from the cached inverse-CDF table, scaled to unit variance.
    Table(&'static TTable, f64),
    /// Student-t by the polar method: `nu`, `−2/nu`, unit-variance scale `√((nu−2)/nu)`.
    T { nu: f64, exp: f64, scale: f64 },
    /// Standard normal.
    Normal,
}

impl Shock {
    /// Unit-variance Student-t with `nu > 2` degrees of freedom.
    pub(crate) fn student_t(nu: f64) -> Self {
        let scale = ((nu - 2.0) / nu).sqrt();
        if nu.fract() == 0.0
            && let Some(t) = TTable::get(nu as u32)
        {
            return Shock::Table(t, scale);
        }
        Shock::T {
            nu,
            exp: -2.0 / nu,
            scale: ((nu - 2.0) / nu).sqrt(),
        }
    }

    /// One shock with mean 0 and variance 1.
    ///
    /// Student-t by Bailey's polar method (1994), exact for any `ν`: `U, V ~ U(−1, 1)`, `W = U² + V²`, rejected
    /// unless `W < 1`; then `T = U·√(ν(W^{−2/ν} − 1)/W)`. About 1.27 words of the stream per draw, against three
    /// for the normal-over-chi-square construction.
    #[inline(always)] // measured: about 1 ns per shock saved in the conditional simulation (WP-47)
    #[allow(clippy::inline_always)]
    pub(crate) fn draw(&self, d: &mut Draws) -> f64 {
        match *self {
            Shock::Table(t, scale) => scale * t.sample(d.unit()),
            Shock::T { nu, exp, scale } => loop {
                let u = 2.0 * d.unit() - 1.0;
                let v = 2.0 * d.unit() - 1.0;
                let w = u * u + v * v;
                if w < 1.0 {
                    let wp = (exp * w.ln()).exp();
                    return scale * u * (nu * (wp - 1.0) / w).sqrt();
                }
            },
            Shock::Normal => StandardNormal.sample(&mut d.rng),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    Target,
    Stop,
    Timeout,
}

/// Simulates the plan's paths from an addressed random stream; deterministic for a given request and key.
///
/// Each pair shares its shocks with opposite signs; each path draws its own bridge uniforms. If a step touches
/// both barriers, the stop is taken. With an entry stage (`conditional` entry model) the paths start at the last
/// close and are scored given entry (see [`super::conditional`]); without one every path starts at the entry.
pub fn simulate_outcome(req: &OutcomeRequest, key: &RngKey) -> Result<RawOutcome, ModelError> {
    req.validate()?;
    match req.entry_stage {
        Some(stage) => Ok(super::conditional::simulate_conditional(req, &stage, key)),
        None => Ok(simulate_immediate(req, key)),
    }
}

/// The `immediate` simulation: every path starts at the entry price at `as_of` (docs/07 §6.2).
pub(crate) fn simulate_immediate(req: &OutcomeRequest, key: &RngKey) -> RawOutcome {
    let shock = match req.shocks {
        Shocks::StudentT(nu) => Shock::student_t(nu),
        Shocks::Gaussian => Shock::Normal,
    };
    let (a, b, risk) = req.barriers();
    let (sigma, mu, drift_used, sigma_used) = req.minute_paths();
    let n = sigma.len();
    let inv2v: Vec<f64> = sigma
        .iter()
        .map(|s| if *s > 0.0 { 2.0 / (s * s) } else { f64::INFINITY })
        .collect();
    let (r_t, r_s) = (req.r_target(), req.r_stop());
    let e = req.entry;
    let long = req.side == Side::Long;
    let timeout_r = |x: f64| {
        if long {
            e * x.exp_m1() / risk
        } else {
            -e * (-x).exp_m1() / risk
        }
    };
    let mae_r = |xmin: f64| {
        if xmin >= 0.0 {
            0.0
        } else if long {
            -e * xmin.exp_m1() / risk
        } else {
            e * (-xmin).exp_m1() / risk
        }
    };

    let pairs = req.pairs as usize;
    let mut rng = Draws::new(key);
    let mut rs = Vec::with_capacity(2 * pairs);
    let mut maes = Vec::with_capacity(2 * pairs);
    let (mut n_t, mut n_s) = (0usize, 0usize);
    let (mut sum_timeout_r, mut sum_timeout_r2, mut n_timeout) = (0.0, 0.0, 0usize);
    let (mut pair_sum, mut pair_sq) = (0.0, 0.0);

    let mut zbuf = [0.0f64; SHOCK_CHUNK];
    for _ in 0..pairs {
        let mut x = [0.0f64; 2];
        let mut xmin = [0.0f64; 2];
        let mut end = [End::Timeout; 2];
        let mut alive = 2u8;
        let mut i0 = 0;
        while i0 < n && alive > 0 {
            // shocks in chunks: independent draws in a tight loop pipeline far better than one per step
            let m = SHOCK_CHUNK.min(n - i0);
            for z in &mut zbuf[..m] {
                *z = shock.draw(&mut rng);
            }
            for (j, zj) in zbuf[..m].iter().enumerate() {
                if alive == 0 {
                    break;
                }
                let i = i0 + j;
                let z = zj * sigma[i];
                for p in 0..2 {
                    if end[p] != End::Timeout {
                        continue;
                    }
                    let x0 = x[p];
                    let x1 = x0 + mu[i] + if p == 0 { z } else { -z };
                    let touched = |d0: f64, d1: f64, rng: &mut Draws| {
                        // d0, d1: distances to the barrier (both positive)
                        let ex = d0 * d1 * inv2v[i];
                        ex < BRIDGE_SKIP && rng.unit() < (-ex).exp()
                    };
                    let hit_stop = x1 <= -b || touched(x0 + b, x1 + b, &mut rng);
                    if hit_stop {
                        end[p] = End::Stop;
                        alive -= 1;
                        continue;
                    }
                    let hit_target = x1 >= a || touched(a - x0, a - x1, &mut rng);
                    if hit_target {
                        end[p] = End::Target;
                        alive -= 1;
                        continue;
                    }
                    x[p] = x1;
                    if x1 < xmin[p] {
                        xmin[p] = x1;
                    }
                }
            }
            i0 += m;
        }
        let mut hits = 0.0;
        for p in 0..2 {
            let (r, m) = match end[p] {
                End::Target => {
                    n_t += 1;
                    hits += 0.5;
                    (r_t, mae_r(xmin[p]))
                }
                End::Stop => {
                    n_s += 1;
                    (r_s, 1.0)
                }
                End::Timeout => {
                    let r = timeout_r(x[p]);
                    sum_timeout_r += r;
                    sum_timeout_r2 += r * r;
                    n_timeout += 1;
                    (r, mae_r(xmin[p]))
                }
            };
            rs.push(r);
            maes.push(m);
        }
        pair_sum += hits;
        pair_sq += hits * hits;
    }

    let total = (2 * pairs) as f64;
    let p_target = n_t as f64 / total;
    let p_stop = n_s as f64 / total;
    let p_timeout = n_timeout as f64 / total;
    let np = pairs as f64;
    let pair_mean = pair_sum / np;
    let pair_var = if pairs > 1 {
        ((pair_sq - np * pair_mean * pair_mean) / (np - 1.0)).max(0.0)
    } else {
        0.0
    };
    let mean_r = rs.iter().sum::<f64>() / total;
    rs.sort_unstable_by(f64::total_cmp);
    maes.sort_unstable_by(f64::total_cmp);
    RawOutcome {
        horizon_min: n as u32,
        p_target,
        p_stop,
        p_timeout,
        se_target: (pair_var / np).sqrt(),
        mean_r,
        mean_r_timeout: if n_timeout > 0 {
            sum_timeout_r / n_timeout as f64
        } else {
            0.0
        },
        mean_r2_timeout: if n_timeout > 0 {
            sum_timeout_r2 / n_timeout as f64
        } else {
            0.0
        },
        r_quantiles: [
            quantile(&rs, 0.05),
            quantile(&rs, 0.25),
            quantile(&rs, 0.5),
            quantile(&rs, 0.75),
            quantile(&rs, 0.95),
        ],
        mae_r_q50: quantile(&maes, 0.5),
        mae_r_q95: quantile(&maes, 0.95),
        r_target: r_t,
        r_stop: r_s,
        n_paths: (2 * pairs) as u32,
        drift_used,
        sigma_used,
        method: OutcomeMethod::MonteCarlo,
        p_entry: None,
        low_entry_support: false,
    }
}

/// Linear-interpolated quantile of sorted data.
pub(crate) fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let h = q * (sorted.len() - 1) as f64;
    let lo = h.floor() as usize;
    let hi = (lo + 1).min(sorted.len() - 1);
    sorted[lo] + (h - lo as f64) * (sorted[hi] - sorted[lo])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The polar sampler has the moments and tail mass of a unit-variance t(5).
    #[test]
    fn table_student_t_matches_t5() {
        check_t5(&Shock::student_t(5.0));
    }

    #[test]
    fn polar_student_t_matches_t5() {
        check_t5(&Shock::T {
            nu: 5.0,
            exp: -0.4,
            scale: (0.6f64).sqrt(),
        });
    }

    fn check_t5(shock: &Shock) {
        let mut rng = Draws::new(&RngKey::new(3, artha_core::rng::tag::TEST + 2, 0, 0));
        let n = 2_000_000;
        let scale = (5.0f64 / 3.0).sqrt(); // back to the standard t(5)
        let (mut s1, mut s2, mut gt2, mut gt3) = (0.0, 0.0, 0usize, 0usize);
        for _ in 0..n {
            let z = shock.draw(&mut rng);
            s1 += z;
            s2 += z * z;
            let t = z * scale;
            gt2 += usize::from(t > 2.0);
            gt3 += usize::from(t > 3.0);
        }
        let nf = f64::from(n);
        let (mean, var) = (s1 / nf, s2 / nf);
        let (p2, p3) = (gt2 as f64 / nf, gt3 as f64 / nf);
        println!("mean {mean:.5} var {var:.4} P(T>2) {p2:.5} P(T>3) {p3:.5}");
        assert!(mean.abs() < 0.003);
        assert!((var - 1.0).abs() < 0.02);
        // t(5) upper tails: P(T > 2) = 0.050970, P(T > 3) = 0.015050
        assert!((p2 - 0.050_970).abs() < 4.0 * (0.051f64 * 0.949 / nf).sqrt());
        assert!((p3 - 0.015_050).abs() < 4.0 * (0.015f64 * 0.985 / nf).sqrt());
    }
}
