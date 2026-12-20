//! The `conditional` entry model of the outcome simulation (docs/07 §6.2, WP-47): paths start at the last close,
//! each antithetic pair carries one day type's drift, a path enters only if it reaches the entry before the
//! entry expires, and the result is scored over the paths that entered.

use super::sim::{BRIDGE_SKIP, Draws, End, SHOCK_CHUNK, Shock, quantile, simulate_immediate};
use super::{OutcomeRequest, RawOutcome, Shocks};
use crate::stream::RngKey;
use artha_core::inference::OutcomeMethod;
use artha_core::plan::Side;

/// Fewest entered paths for a conditional estimate; below it the estimate falls back to `immediate` and says
/// `low_entry_support` (docs/07 §6.2).
pub const MIN_ENTERED_PATHS: u32 = 256;

/// How a plan's entry order fills, in the plan's favourable direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// Enters when the price moves in the plan's favour to the entry: a stop-entry (a stop-limit buy for a long).
    Rise,
    /// Enters when the price moves against the plan to the entry: a limit entry (a limit buy for a long).
    Fall,
    /// Enters at the next bar whatever the price: a market entry.
    AtMarket,
}

/// What the `conditional` entry model needs beyond the plan's barriers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntryStage<'a> {
    /// Last close at `as_of`, where the paths start (dollars).
    pub last_px: f64,
    /// How the entry fills.
    pub kind: EntryKind,
    /// Minutes from `as_of` to the entry's expiry; a path can enter in the first `window_min` simulated minutes.
    pub window_min: u32,
    /// Day-type posterior at `as_of` in `PatternKind::INTRADAY` order: the share of pairs given each type.
    pub weights: [f64; 5],
    /// Each day type's drift per remaining five-minute step (units of `σ_day`), in the same order; empty to give
    /// every path the request's own drift (one type).
    pub type_paths: &'a [Vec<f64>],
}

/// Splits `pairs` among types in proportion to `weights` by largest remainder (ties to the lower index), so no
/// random draw is spent. Non-finite or negative weights count as zero; all-zero weights give all zeros.
pub fn allocate_pairs(weights: &[f64], pairs: u32) -> Vec<u32> {
    let w: Vec<f64> = weights
        .iter()
        .map(|x| if x.is_finite() && *x > 0.0 { *x } else { 0.0 })
        .collect();
    let total: f64 = w.iter().sum();
    if total <= 0.0 || pairs == 0 {
        return vec![0; w.len()];
    }
    let quota: Vec<f64> = w.iter().map(|x| x / total * f64::from(pairs)).collect();
    let mut alloc: Vec<u32> = quota.iter().map(|q| q.floor() as u32).collect();
    let mut left = pairs.saturating_sub(alloc.iter().sum());
    let mut order: Vec<usize> = (0..w.len()).filter(|&k| w[k] > 0.0).collect();
    order.sort_by(|&i, &j| {
        (quota[j] - quota[j].floor())
            .total_cmp(&(quota[i] - quota[i].floor()))
            .then(i.cmp(&j))
    });
    for &k in order.iter().cycle() {
        if left == 0 {
            break;
        }
        alloc[k] += 1;
        left -= 1;
    }
    alloc
}

/// Brownian-bridge touch inside one step: distances `d0`, `d1` (both positive) to a barrier at the step's ends,
/// `iv = 2/σ²_s`; touched with probability `exp(−d0·d1·iv)`, one uniform drawn unless the exponent is huge.
#[inline]
fn touched(d0: f64, d1: f64, iv: f64, rng: &mut Draws) -> bool {
    let ex = d0 * d1 * iv;
    ex < BRIDGE_SKIP && rng.unit() < (-ex).exp()
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    /// Not entered yet; `y` is the favourable log distance from the last close.
    Waiting,
    /// Entered; `x` is the favourable log distance from the entry.
    In,
    /// Entered and resolved at a barrier.
    Done(End),
    /// Never entered before the entry expired.
    Never,
}

/// Simulates the plan given entry. Paths whose entry is already at or through the price (or a market entry)
/// all enter at step 0, which is the `immediate` model, reported with `p_entry = 1`.
pub(crate) fn simulate_conditional(req: &OutcomeRequest, stage: &EntryStage, key: &RngKey) -> RawOutcome {
    let e_fav = match req.side {
        Side::Long => (req.entry / stage.last_px).ln(),
        Side::Short => (stage.last_px / req.entry).ln(),
    };
    let through = match stage.kind {
        EntryKind::AtMarket => true,
        EntryKind::Rise => e_fav <= 0.0,
        EntryKind::Fall => e_fav >= 0.0,
    };
    if through {
        let mut raw = simulate_immediate(req, key);
        raw.p_entry = Some(1.0);
        return raw;
    }
    let shock = match req.shocks {
        Shocks::StudentT(nu) => Shock::student_t(nu),
        Shocks::Gaussian => Shock::Normal,
    };
    let (a, b, risk) = req.barriers();
    let var = req.minute_var();
    let var_sum: f64 = var.iter().sum();
    let sigma: Vec<f64> = var.iter().map(|v| v.sqrt()).collect();
    let n = sigma.len();
    let window = (stage.window_min as usize).min(n);
    let inv2v: Vec<f64> = sigma
        .iter()
        .map(|s| if *s > 0.0 { 2.0 / (s * s) } else { f64::INFINITY })
        .collect();

    // Day types: the pairs of each type, and that type's per-minute drift (capped per type).
    let alloc = allocate_pairs(&stage.weights, req.pairs);
    let groups: Vec<(u32, Vec<f64>)> =
        if stage.type_paths.is_empty() || alloc.iter().sum::<u32>() != req.pairs {
            vec![(req.pairs, req.minute_drift(None, var_sum))]
        } else {
            alloc
                .iter()
                .enumerate()
                .filter(|(_, c)| **c > 0)
                .map(|(k, &c)| {
                    (
                        c,
                        req.minute_drift(stage.type_paths.get(k).map(Vec::as_slice), var_sum),
                    )
                })
                .collect()
        };
    let total_pairs = f64::from(req.pairs);
    let drift_used: f64 = groups
        .iter()
        .map(|(c, mu)| f64::from(*c) / total_pairs * mu.iter().sum::<f64>())
        .sum();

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
    // Waiting paths cross when `sgn·(e − y)` reaches zero: a rise for a stop-entry, a fall for a limit entry.
    let sgn = if stage.kind == EntryKind::Rise { 1.0 } else { -1.0 };

    let mut rng = Draws::new(key);
    let mut rs = Vec::with_capacity(2 * req.pairs as usize);
    let mut maes = Vec::with_capacity(2 * req.pairs as usize);
    let (mut n_t, mut n_s, mut n_ent) = (0usize, 0usize, 0usize);
    let (mut sum_timeout_r, mut sum_timeout_r2, mut n_timeout) = (0.0, 0.0, 0usize);
    let mut pair_hm: Vec<(f64, f64)> = Vec::with_capacity(req.pairs as usize);
    let mut zbuf = [0.0f64; SHOCK_CHUNK];
    for (count, mu) in &groups {
        let mu: &[f64] = mu;
        let (sigma, inv2v): (&[f64], &[f64]) = (&sigma, &inv2v);
        for _ in 0..*count {
            let mut pos = [0.0f64; 2]; // y while waiting, x once in
            let mut xmin = [0.0f64; 2];
            let mut phase = [Phase::Waiting; 2];
            let mut alive = 2u8;
            let mut waiting = 2u8;
            let mut i0 = 0;
            while i0 < n && alive > 0 {
                let m = SHOCK_CHUNK.min(n - i0);
                for z in &mut zbuf[..m] {
                    *z = shock.draw(&mut rng);
                }
                for (j, zj) in zbuf[..m].iter().enumerate() {
                    if alive == 0 {
                        break;
                    }
                    let i = i0 + j;
                    if i == window && waiting > 0 {
                        // The entry has expired: paths still waiting never enter.
                        for ph in &mut phase {
                            if *ph == Phase::Waiting {
                                *ph = Phase::Never;
                                alive -= 1;
                            }
                        }
                        waiting = 0;
                        if alive == 0 {
                            break;
                        }
                    }
                    let z = zj * sigma[i];
                    if waiting == 0 {
                        // Every live path has entered: the step of the immediate model, kept as tight as it is.
                        for p in 0..2 {
                            if phase[p] != Phase::In {
                                continue;
                            }
                            let x0 = pos[p];
                            let x1 = x0 + mu[i] + if p == 0 { z } else { -z };
                            if x1 <= -b || touched(x0 + b, x1 + b, inv2v[i], &mut rng) {
                                phase[p] = Phase::Done(End::Stop);
                                alive -= 1;
                                continue;
                            }
                            if x1 >= a || touched(a - x0, a - x1, inv2v[i], &mut rng) {
                                phase[p] = Phase::Done(End::Target);
                                alive -= 1;
                                continue;
                            }
                            pos[p] = x1;
                            if x1 < xmin[p] {
                                xmin[p] = x1;
                            }
                        }
                        continue;
                    }
                    let iv = inv2v[i];
                    for p in 0..2 {
                        let step = mu[i] + if p == 0 { z } else { -z };
                        match phase[p] {
                            Phase::In => {
                                let (x0, x1) = (pos[p], pos[p] + step);
                                if x1 <= -b || touched(x0 + b, x1 + b, iv, &mut rng) {
                                    phase[p] = Phase::Done(End::Stop);
                                    alive -= 1;
                                } else if x1 >= a || touched(a - x0, a - x1, iv, &mut rng) {
                                    phase[p] = Phase::Done(End::Target);
                                    alive -= 1;
                                } else {
                                    pos[p] = x1;
                                    if x1 < xmin[p] {
                                        xmin[p] = x1;
                                    }
                                }
                            }
                            Phase::Waiting => {
                                let y1 = pos[p] + step;
                                let (d0, d1) = (sgn * (e_fav - pos[p]), sgn * (e_fav - y1));
                                if !(d1 <= 0.0 || touched(d0, d1, iv, &mut rng)) {
                                    pos[p] = y1;
                                    continue;
                                }
                                // Entered inside this minute at the entry level. The stop may still be hit after
                                // the entry in the same bar; the target may not (docs/10 §3.5 rules 2 and 3).
                                waiting -= 1;
                                let x1 = y1 - e_fav;
                                if x1 <= -b || touched(b, x1 + b, iv, &mut rng) {
                                    phase[p] = Phase::Done(End::Stop);
                                    alive -= 1;
                                } else {
                                    phase[p] = Phase::In;
                                    pos[p] = x1;
                                    xmin[p] = x1.min(0.0);
                                }
                            }
                            Phase::Done(_) | Phase::Never => {}
                        }
                    }
                }
                i0 += m;
            }
            let (mut hits, mut entered) = (0.0, 0.0);
            for p in 0..2 {
                let (r, mae) = match phase[p] {
                    Phase::Waiting | Phase::Never => continue,
                    Phase::Done(End::Target) => {
                        n_t += 1;
                        hits += 1.0;
                        (r_t, mae_r(xmin[p]))
                    }
                    Phase::Done(End::Stop) => {
                        n_s += 1;
                        (r_s, 1.0)
                    }
                    Phase::In | Phase::Done(End::Timeout) => {
                        let r = timeout_r(pos[p]);
                        sum_timeout_r += r;
                        sum_timeout_r2 += r * r;
                        n_timeout += 1;
                        (r, mae_r(xmin[p]))
                    }
                };
                n_ent += 1;
                entered += 1.0;
                rs.push(r);
                maes.push(mae);
            }
            pair_hm.push((hits, entered));
        }
    }

    let total = 2.0 * total_pairs;
    let p_entry = n_ent as f64 / total;
    if (n_ent as u32) < MIN_ENTERED_PATHS {
        let mut raw = simulate_immediate(req, key);
        raw.p_entry = Some(p_entry);
        raw.low_entry_support = true;
        return raw;
    }
    let ne = n_ent as f64;
    let p_target = n_t as f64 / ne;
    // Ratio estimator over pairs: var(p) ≈ Σ (h_i − p·m_i)² / (P(P − 1)) / m̄².
    let m_bar = ne / total_pairs;
    let ss: f64 = pair_hm.iter().map(|(h, m)| (h - p_target * m).powi(2)).sum();
    let se_target = if req.pairs > 1 {
        (ss / (total_pairs * (total_pairs - 1.0))).sqrt() / m_bar
    } else {
        0.0
    };
    let mean_r = rs.iter().sum::<f64>() / ne;
    rs.sort_unstable_by(f64::total_cmp);
    maes.sort_unstable_by(f64::total_cmp);
    RawOutcome {
        horizon_min: n as u32,
        p_target,
        p_stop: n_s as f64 / ne,
        p_timeout: n_timeout as f64 / ne,
        se_target,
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
        n_paths: total as u32,
        drift_used,
        sigma_used: var_sum.sqrt(),
        method: OutcomeMethod::MonteCarlo,
        p_entry: Some(p_entry),
        low_entry_support: false,
    }
}

#[cfg(test)]
mod tests;
