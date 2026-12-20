//! A K-state hidden Markov model with independent Gaussian emissions on `(r, v)`, fitted by regularised
//! Baum–Welch with scaled forward–backward recursions (Rabiner 1989; docs/07 §3).

use std::f64::consts::PI;

/// Weak priors of the regularised fit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HmmPrior {
    /// Dirichlet weight on self-transitions `α_kk` (off-diagonal weights are 1).
    pub sticky_alpha: f64,
    /// Pseudo-observations `ν₀` of the variance prior.
    pub nu0: f64,
    /// Variance floor as a share of the pooled sample variance.
    pub var_floor: f64,
    /// Stop when the log posterior improves by less than this.
    pub tol: f64,
    /// Iteration cap.
    pub max_iter: u32,
}

impl Default for HmmPrior {
    fn default() -> Self {
        Self {
            sticky_alpha: 20.0,
            nu0: 2.0,
            var_floor: 0.05,
            tol: 1e-6,
            max_iter: 200,
        }
    }
}

/// HMM parameters: initial distribution, row-stochastic transitions, per-state Gaussian emissions.
#[derive(Debug, Clone, PartialEq)]
pub struct GaussianHmm {
    /// Initial distribution `π`.
    pub pi: Vec<f64>,
    /// Transitions, row-major `K×K`: `a[j*K + k] = P(Z_{d+1}=k | Z_d=j)`.
    pub a: Vec<f64>,
    /// Mean of `r` per state (`μ_k`).
    pub mu_r: Vec<f64>,
    /// Variance of `r` per state (`s²_k`).
    pub var_r: Vec<f64>,
    /// Mean of `v` per state (`m_k`).
    pub mu_v: Vec<f64>,
    /// Variance of `v` per state (`q²_k`).
    pub var_v: Vec<f64>,
}

/// The result of a fit.
#[derive(Debug, Clone, PartialEq)]
pub struct HmmFit {
    /// Fitted parameters, states ordered by `mu_v` ascending.
    pub hmm: GaussianHmm,
    /// Effective count per state, `n_s = Σ_t γ_t(s)`, from the E-step of the returned parameters (same order).
    pub occupancy: Vec<f64>,
    /// Log posterior at the end.
    pub log_post: f64,
    /// EM iterations run.
    pub iterations: u32,
    /// True if the tolerance was reached before the cap.
    pub converged: bool,
}

fn ln_normal(x: f64, m: f64, v: f64) -> f64 {
    -0.5 * ((2.0 * PI * v).ln() + (x - m) * (x - m) / v)
}

fn moments(x: impl Iterator<Item = f64> + Clone) -> (f64, f64) {
    let n = x.clone().count().max(1) as f64;
    let m = x.clone().sum::<f64>() / n;
    let v = x.map(|y| (y - m) * (y - m)).sum::<f64>() / n;
    (m, v)
}

impl GaussianHmm {
    /// Number of states.
    pub fn k(&self) -> usize {
        self.pi.len()
    }

    /// Log emission density of `(r, v)` in state `k`.
    pub fn ln_emission(&self, k: usize, r: f64, v: f64) -> f64 {
        ln_normal(r, self.mu_r[k], self.var_r[k]) + ln_normal(v, self.mu_v[k], self.var_v[k])
    }

    /// Initial parameters: sort by `v`, cut into K equal groups, each state from its group's moments;
    /// transitions from the prior mean, uniform `π`.
    pub fn initial(obs: &[(f64, f64)], k: usize, prior: &HmmPrior) -> Self {
        let mut idx: Vec<usize> = (0..obs.len()).collect();
        idx.sort_by(|&i, &j| obs[i].1.total_cmp(&obs[j].1).then(i.cmp(&j)));
        let (_, pool_r) = moments(obs.iter().map(|o| o.0));
        let (_, pool_v) = moments(obs.iter().map(|o| o.1));
        let n = obs.len();
        let mut h = Self {
            pi: vec![1.0 / k as f64; k],
            a: prior_mean_transitions(k, prior.sticky_alpha),
            mu_r: vec![0.0; k],
            var_r: vec![pool_r.max(1e-12); k],
            mu_v: vec![0.0; k],
            var_v: vec![pool_v.max(1e-12); k],
        };
        for s in 0..k {
            let lo = s * n / k;
            let hi = ((s + 1) * n / k).max(lo + 1).min(n);
            let g = &idx[lo.min(n.saturating_sub(1))..hi];
            let (mr, vr) = moments(g.iter().map(|&i| obs[i].0));
            let (mv, vv) = moments(g.iter().map(|&i| obs[i].1));
            h.mu_r[s] = mr;
            h.mu_v[s] = mv;
            h.var_r[s] = vr.max(prior.var_floor * pool_r).max(1e-12);
            h.var_v[s] = vv.max(prior.var_floor * pool_v).max(1e-12);
        }
        h
    }

    /// Reorders states by `mu_v` ascending (ties by index), permuting every parameter.
    #[must_use]
    pub fn sorted_by_mu_v(&self) -> Self {
        self.permuted(&self.mu_v_order())
    }

    /// The state order by `mu_v` ascending (ties by index): `ord[new] = old`.
    fn mu_v_order(&self) -> Vec<usize> {
        let mut ord: Vec<usize> = (0..self.k()).collect();
        ord.sort_by(|&i, &j| self.mu_v[i].total_cmp(&self.mu_v[j]).then(i.cmp(&j)));
        ord
    }

    /// Parameters with the states reordered, `ord[new] = old`.
    fn permuted(&self, ord: &[usize]) -> Self {
        let k = self.k();
        let pick = |v: &[f64]| ord.iter().map(|&i| v[i]).collect::<Vec<f64>>();
        let mut a = vec![0.0; k * k];
        for (ni, &oi) in ord.iter().enumerate() {
            for (nj, &oj) in ord.iter().enumerate() {
                a[ni * k + nj] = self.a[oi * k + oj];
            }
        }
        Self {
            pi: pick(&self.pi),
            a,
            mu_r: pick(&self.mu_r),
            var_r: pick(&self.var_r),
            mu_v: pick(&self.mu_v),
            var_v: pick(&self.var_v),
        }
    }

    /// One-step prediction `α·A`.
    pub fn predict(&self, alpha: &[f64]) -> Vec<f64> {
        let k = self.k();
        (0..k)
            .map(|j| (0..k).map(|i| alpha[i] * self.a[i * k + j]).sum())
            .collect()
    }

    /// Bayes update of a prior over states with per-state log likelihoods (max-subtracted, normalised).
    pub fn update(prior: &[f64], ln_lik: &[f64]) -> Vec<f64> {
        let mx = ln_lik.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mut post: Vec<f64> = prior
            .iter()
            .zip(ln_lik)
            .map(|(p, l)| p * (l - mx).exp())
            .collect();
        let s: f64 = post.iter().sum();
        if s > 0.0 && s.is_finite() {
            for x in &mut post {
                *x /= s;
            }
            post
        } else {
            prior.to_vec()
        }
    }

    /// The filtered distribution after each observation (Hamilton filter), starting from `π`.
    pub fn filter(&self, obs: &[(f64, f64)]) -> Vec<Vec<f64>> {
        let k = self.k();
        let mut out = Vec::with_capacity(obs.len());
        let mut alpha: Option<Vec<f64>> = None;
        for &(r, v) in obs {
            let prior = match &alpha {
                None => self.pi.clone(),
                Some(a) => self.predict(a),
            };
            let ll: Vec<f64> = (0..k).map(|s| self.ln_emission(s, r, v)).collect();
            let a = Self::update(&prior, &ll);
            out.push(a.clone());
            alpha = Some(a);
        }
        out
    }

    /// Fits by regularised EM from `init` (or the quantile initialisation). Needs at least `2K` observations.
    pub fn fit(obs: &[(f64, f64)], k: usize, init: Option<&GaussianHmm>, prior: &HmmPrior) -> Option<HmmFit> {
        if k == 0 || obs.len() < 2 * k {
            return None;
        }
        let (_, pool_r) = moments(obs.iter().map(|o| o.0));
        let (_, pool_v) = moments(obs.iter().map(|o| o.1));
        let pool = (pool_r.max(1e-12), pool_v.max(1e-12));
        let mut h = match init {
            Some(h0) if h0.k() == k => h0.clone(),
            _ => Self::initial(obs, k, prior),
        };
        let mut ws = Workspace::new(obs.len(), k);
        let mut last = f64::NEG_INFINITY;
        let mut converged = false;
        let mut iterations = 0;
        for it in 1..=prior.max_iter {
            iterations = it;
            let ll = ws.e_step(&h, obs);
            let lp = ll + h.ln_prior(prior, pool);
            if !lp.is_finite() {
                return None;
            }
            if lp - last < prior.tol && it > 1 {
                converged = true;
                break;
            }
            last = lp;
            h = ws.m_step(&h, obs, prior, pool);
        }
        if !converged {
            let ll = ws.e_step(&h, obs);
            last = ll + h.ln_prior(prior, pool);
        }
        let ord = h.mu_v_order();
        let occ = ws.occupancy();
        Some(HmmFit {
            hmm: h.permuted(&ord),
            occupancy: ord.iter().map(|&i| occ[i]).collect(),
            log_post: last,
            iterations,
            converged,
        })
    }

    /// Log prior density (up to a constant) of the transition and variance priors.
    fn ln_prior(&self, prior: &HmmPrior, pool: (f64, f64)) -> f64 {
        let k = self.k();
        let mut lp = 0.0;
        for j in 0..k {
            let a = self.a[j * k + j];
            if a > 0.0 {
                lp += (prior.sticky_alpha - 1.0) * a.ln();
            }
        }
        let half = prior.nu0 / 2.0;
        for s in 0..k {
            lp += -half * self.var_r[s].ln() - half * pool.0 / self.var_r[s];
            lp += -half * self.var_v[s].ln() - half * pool.1 / self.var_v[s];
        }
        lp
    }
}

/// Transition matrix at the Dirichlet prior mean: `α_kk/(α_kk + K − 1)` on the diagonal.
pub fn prior_mean_transitions(k: usize, sticky: f64) -> Vec<f64> {
    let den = sticky + (k as f64 - 1.0);
    let mut a = vec![1.0 / den; k * k];
    for j in 0..k {
        a[j * k + j] = sticky / den;
    }
    a
}

/// Reusable buffers of the scaled forward–backward pass.
struct Workspace {
    k: usize,
    /// Max-subtracted emissions `b̃_k(t) = exp(ln b_k(y_t) − max_k)`.
    b: Vec<f64>,
    alpha: Vec<f64>,
    beta: Vec<f64>,
    c: Vec<f64>,
    xi: Vec<f64>,
}

impl Workspace {
    fn new(n: usize, k: usize) -> Self {
        Self {
            k,
            b: vec![0.0; n * k],
            alpha: vec![0.0; n * k],
            beta: vec![0.0; n * k],
            c: vec![0.0; n],
            xi: vec![0.0; k * k],
        }
    }

    /// Scaled forward–backward; returns the log likelihood and leaves `γ ∝ α̂·β̂` and summed `ξ` in place.
    fn e_step(&mut self, h: &GaussianHmm, obs: &[(f64, f64)]) -> f64 {
        let k = self.k;
        let n = obs.len();
        let mut ll = 0.0;
        for (t, &(r, v)) in obs.iter().enumerate() {
            let row = &mut self.b[t * k..(t + 1) * k];
            for (s, x) in row.iter_mut().enumerate() {
                *x = h.ln_emission(s, r, v);
            }
            let mx = row.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            for x in row.iter_mut() {
                *x = (*x - mx).exp();
            }
            ll += mx;
        }
        // forward
        for t in 0..n {
            let mut ct = 0.0;
            for s in 0..k {
                let pred = if t == 0 {
                    h.pi[s]
                } else {
                    (0..k).map(|j| self.alpha[(t - 1) * k + j] * h.a[j * k + s]).sum()
                };
                let x = pred * self.b[t * k + s];
                self.alpha[t * k + s] = x;
                ct += x;
            }
            let ct = ct.max(f64::MIN_POSITIVE);
            self.c[t] = ct;
            for s in 0..k {
                self.alpha[t * k + s] /= ct;
            }
            ll += ct.ln();
        }
        // backward
        for s in 0..k {
            self.beta[(n - 1) * k + s] = 1.0;
        }
        for t in (0..n - 1).rev() {
            for j in 0..k {
                let mut acc = 0.0;
                for s in 0..k {
                    acc += h.a[j * k + s] * self.b[(t + 1) * k + s] * self.beta[(t + 1) * k + s];
                }
                self.beta[t * k + j] = acc / self.c[t + 1];
            }
        }
        // ξ summed over t
        self.xi.iter_mut().for_each(|x| *x = 0.0);
        for t in 0..n - 1 {
            for j in 0..k {
                let aj = self.alpha[t * k + j];
                for s in 0..k {
                    self.xi[j * k + s] +=
                        aj * h.a[j * k + s] * self.b[(t + 1) * k + s] * self.beta[(t + 1) * k + s]
                            / self.c[t + 1];
                }
            }
        }
        ll
    }

    /// `Σ_t γ_t(s)` per state from the last E-step (`γ_t(s) = α̂_t(s)·β̂_t(s)`, which sums to one over `s`).
    fn occupancy(&self) -> Vec<f64> {
        let k = self.k;
        let n = self.c.len();
        (0..k)
            .map(|s| (0..n).map(|t| self.alpha[t * k + s] * self.beta[t * k + s]).sum())
            .collect()
    }

    /// The M-step with the Dirichlet transition prior and the shrunk, floored variances.
    fn m_step(&self, h: &GaussianHmm, obs: &[(f64, f64)], prior: &HmmPrior, pool: (f64, f64)) -> GaussianHmm {
        let k = self.k;
        let n = obs.len();
        let gamma = |t: usize, s: usize| self.alpha[t * k + s] * self.beta[t * k + s];
        let mut out = h.clone();
        // π from γ_1
        let g0: f64 = (0..k).map(|s| gamma(0, s)).sum();
        for (s, p) in out.pi.iter_mut().enumerate() {
            *p = (gamma(0, s) / g0).max(1e-12);
        }
        let ps: f64 = out.pi.iter().sum();
        out.pi.iter_mut().for_each(|p| *p /= ps);
        // transitions
        for j in 0..k {
            let row: Vec<f64> = (0..k)
                .map(|s| {
                    let alpha = if s == j { prior.sticky_alpha } else { 1.0 };
                    (self.xi[j * k + s] + alpha - 1.0).max(0.0)
                })
                .collect();
            let tot: f64 = row.iter().sum();
            for s in 0..k {
                out.a[j * k + s] = if tot > 0.0 { row[s] / tot } else { 1.0 / k as f64 };
            }
        }
        // emissions
        for s in 0..k {
            let mut nk = 0.0;
            let (mut sr, mut sv) = (0.0, 0.0);
            for (t, &(r, v)) in obs.iter().enumerate().take(n) {
                let g = gamma(t, s);
                nk += g;
                sr += g * r;
                sv += g * v;
            }
            if nk > 1e-9 {
                out.mu_r[s] = sr / nk;
                out.mu_v[s] = sv / nk;
            }
            let (mut qr, mut qv) = (0.0, 0.0);
            for (t, &(r, v)) in obs.iter().enumerate() {
                let g = gamma(t, s);
                qr += g * (r - out.mu_r[s]).powi(2);
                qv += g * (v - out.mu_v[s]).powi(2);
            }
            out.var_r[s] = ((qr + prior.nu0 * pool.0) / (nk + prior.nu0)).max(prior.var_floor * pool.0);
            out.var_v[s] = ((qv + prior.nu0 * pool.1) / (nk + prior.nu0)).max(prior.var_floor * pool.1);
        }
        out
    }
}
