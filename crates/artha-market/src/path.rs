//! The latent minute path of one symbol-day (docs/05 §1, §4, §5, §7), from the `Path` stream keyed
//! by `(symbol, day)`.
//!
//! ```text
//! r_i,t = β_i·c_M·f_t + γ_i·s_k,t + μ_i,t + σ_i,t·ε_i,t + J_i,t
//! μ_i,t = σ_i,d·(m(τ_t) − m(τ_{t−1})) + drift_day/N  (− κ·(x − x̄) on Range days)
//! σ_i,t = ν·σ_i,d·√u_t·g_t      g²_t = 0.04 + 0.06·ε²_{t−1} + 0.90·g²_{t−1}, g²_0 = 1
//! ```
//!
//! Each minute is split into four 15-second sub-steps: drift evenly, and the unit shock `ε` as a
//! Brownian bridge (`ε/4 + ½·(z_k − z̄)`), so the four increments sum exactly to the minute's return
//! and each carries a quarter of its variance. The output is "latent": prices, rounding, halts and
//! no-trade minutes are applied by `render`, which lets the future splice combine two latent paths.

use crate::factors::FactorPaths;
use crate::profile::Cursor;
use crate::regime::MarketDay;
use crate::rng::{Draw, Stream};
use crate::seasonal::DayShape;
use crate::skeleton::Skeleton;
use crate::tables::day_type;
use crate::universe::SymbolParams;
use artha_core::inference::PatternKind;

/// GARCH(1,1) constant.
pub const GARCH_OMEGA: f64 = 0.04;
/// GARCH(1,1) shock coefficient.
pub const GARCH_ALPHA: f64 = 0.06;
/// GARCH(1,1) persistence.
pub const GARCH_BETA: f64 = 0.90;
/// Jump size scale in units of `σ_i,d`.
pub const JUMP_SCALE: f64 = 0.5;
/// Most random jumps applied per session.
pub const MAX_JUMPS: usize = 8;

/// One simulated minute before rendering.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MinuteLatent {
    /// Log-price increments of the four sub-steps.
    pub sub: [f64; 4],
    /// GARCH multiplier `g_t` of the minute.
    pub g: f64,
    /// Volume before rounding, shares (ignored on no-trade and halted minutes).
    pub volume: f64,
    /// True when the minute has no trades.
    pub no_trade: bool,
    /// Standard normal draws for the bid and ask sizes.
    pub qz: [f64; 2],
}

/// Inputs of one symbol-day simulation.
#[derive(Debug, Clone, Copy)]
pub struct PathInputs<'a> {
    /// Symbol parameters.
    pub params: &'a SymbolParams,
    /// The day's skeleton.
    pub skeleton: &'a Skeleton,
    /// The day's market level.
    pub market: &'a MarketDay,
    /// The day's factor paths.
    pub factors: &'a FactorPaths,
    /// The day's intraday shapes.
    pub shape: &'a DayShape,
}

/// Simulates the latent minutes of a symbol-day into `out` (cleared and refilled; its capacity is
/// reused, so the per-minute loop does not allocate).
pub fn simulate(seed: u64, sym: u32, day_key: u64, inp: &PathInputs<'_>, out: &mut Vec<MinuteLatent>) {
    let PathInputs {
        params: p,
        skeleton: sk,
        market: m,
        factors: f,
        shape,
    } = *inp;
    let n = shape.len();
    let n_pre = shape.n_pre;
    let n_reg = shape.n_reg;
    out.clear();
    out.resize(n, MinuteLatent::default());
    let mut d = Draw::new(seed, Stream::Path, u64::from(sym), day_key);

    // Jumps: Poisson count, uniform regular minute and sub-step, N(0, (0.5·σ_i,d)²) size.
    let mut jumps = [(0usize, 0usize, 0.0f64); MAX_JUMPS + 1];
    let mut nj = 0;
    let k = (d.poisson(p.jump_rate) as usize).min(MAX_JUMPS);
    for _ in 0..k {
        let minute = d.int_inclusive(0, n_reg as u32 - 1) as usize;
        let sub = d.int_inclusive(0, 3) as usize;
        jumps[nj] = (minute, sub, JUMP_SCALE * sk.sigma_day * d.normal());
        nj += 1;
    }
    if let Some((minute, size)) = sk.forced_jump {
        jumps[nj] = ((minute as usize).min(n_reg - 1), 0, size);
        nj += 1;
    }

    let loading = if p.is_benchmark { 1.0 } else { p.beta * m.loading };
    let sector = &f.sectors[p.sector];
    let vol_base = p.adv * sk.volume_mult;
    let drift_per_min = sk.drift_day / n_reg as f64;
    let nu_sigma = sk.nu * sk.sigma_day;
    let range = sk.day_type == PatternKind::Range;
    // The Range pull is predictable reversion, so it is a directional term too (ADR 017).
    let kappa = std::f64::consts::LN_2 / day_type::RANGE_HALF_LIFE_MIN * m.drift_scale;
    let (mut x, mut x_sum, mut x_n) = (0.0f64, 0.0f64, 0.0f64);
    let mut cur = Cursor::new(&sk.profile);
    let mut g2 = 1.0f64;

    for (t, slot) in out.iter_mut().enumerate() {
        let eps = d.t5_unit();
        let z = [d.normal(), d.normal(), d.normal(), d.normal()];
        let zeta = d.normal();
        let no_trade = d.unit() < p.no_trade_p;
        let qz = [d.normal(), d.normal()];

        let g = g2.sqrt();
        let sd = nu_sigma * shape.sd_share[t] * g;
        let common = loading * f.market[t] + p.gamma * sector[t];
        let drift = if t < n_pre {
            0.0
        } else {
            let mut mu = sk.sigma_day * cur.step(&sk.profile, shape.tau_end[t]) + drift_per_min;
            if range {
                // The pull acts on the whole cumulative return (market and sector included).
                let mean = if x_n > 0.0 { x_sum / x_n } else { 0.0 };
                mu -= kappa * (x - mean);
            }
            x += mu + sd * eps + 0.5 * common;
            x_sum += x;
            x_n += 1.0;
            mu
        };
        let zbar = 0.25 * (z[0] + z[1] + z[2] + z[3]);
        let even = 0.25 * (common + drift);
        let mut sub = [0.0; 4];
        for (s, zk) in sub.iter_mut().zip(z) {
            *s = even + sd * (0.25 * eps + 0.5 * (zk - zbar));
        }
        let activity = (1.0 + 0.6 * (eps.abs() - 0.8)).max(0.2);
        let volume = vol_base * shape.vol_share[t] * (0.5 * zeta - 0.125).exp() * activity;
        *slot = MinuteLatent {
            sub,
            g,
            volume,
            no_trade,
            qz,
        };
        g2 = GARCH_OMEGA + GARCH_ALPHA * eps * eps + GARCH_BETA * g2;
    }
    for &(minute, sub, size) in &jumps[..nj] {
        out[n_pre + minute].sub[sub] += size;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regime::{Chain, MarketOverride, MarketState, draw_day};
    use crate::scripts::SymbolOverride;
    use crate::skeleton::{self, SymbolState};
    use crate::universe;

    #[test]
    fn idiosyncratic_day_variance_is_near_target() {
        // A symbol with no market exposure: zero loadings so the day's variance is idiosyncratic.
        let (_, params) = universe::build(9, 20);
        let mut p = params[4];
        p.beta = 0.0;
        p.gamma = 0.0;
        p.jump_rate = 0.0;
        let shape = DayShape::new(390, false);
        let chain = Chain::new(1.0, None);
        let st = SymbolState::initial(&p);
        let mut buf = Vec::new();
        let (mut ratio, mut n) = (0.0, 0.0);
        for day in 0..600u64 {
            let m = draw_day(
                9,
                day,
                &chain,
                MarketState { regime: None, h: 0.0 },
                MarketOverride::default(),
            );
            let f = FactorPaths::generate(9, day, &m, &shape);
            let ov = SymbolOverride {
                day_type: Some(PatternKind::Range),
                ..SymbolOverride::default()
            };
            let mut sk = skeleton::draw(9, 4, day, &p, &st, &m, &ov, 0.0);
            sk.nu = 1.0;
            sk.drift_day = 0.0;
            sk.profile = crate::profile::Profile::FLAT;
            sk.day_type = PatternKind::TrendUp; // flat profile, no Range pull: pure noise
            let inp = PathInputs {
                params: &p,
                skeleton: &sk,
                market: &m,
                factors: &f,
                shape: &shape,
            };
            simulate(9, 4, day, &inp, &mut buf);
            let r: f64 = buf.iter().map(|x| x.sub.iter().sum::<f64>()).sum();
            ratio += r * r / (sk.sigma_day * sk.sigma_day);
            n += 1.0;
            assert!(buf.iter().all(|x| x.volume > 0.0 && x.g > 0.0));
        }
        // Unit-mean GARCH and unit-variance shocks: E[r²/σ²] ≈ 1.
        let v = ratio / n;
        assert!((v - 1.0).abs() < 0.15, "variance ratio {v}");
    }
}
