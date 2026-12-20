//! Calibration (docs/07 §7): isotonic maps for `P(target)` with three statuses and Wilson intervals, the
//! per-playbook offsets on the pooled map (docs/07 §7.2, WP-44), and the day-type temperature fitted by
//! golden-section search.

mod isotonic;
mod temperature;

pub use isotonic::{IsotonicBlock, IsotonicMap, isotonic_fit, wilson};
pub use temperature::{
    TEMPERATURE_MIN_CASES, TEMPERATURE_RANGE, TemperatureFit, fit_day_temperature, golden_section_min,
};

use artha_core::config::siddhi::SiddhiConfig;
use artha_core::inference::{CalibrationStatus, Prob};
use std::collections::BTreeMap;

/// Normal quantile of the 90% interval.
pub const Z90: f64 = 1.645;
/// Half-width of the interval of an uncalibrated probability.
pub const UNCALIBRATED_HALF: f64 = 0.15;
/// Clip range of the uncalibrated interval.
pub const UNCALIBRATED_CLIP: (f64, f64) = (0.01, 0.99);

/// Prior weight `k` of a playbook offset: the offset's weight is `n_s / (n_s + k)` (docs/07 §7.2).
pub const OFFSET_PRIOR_CASES: f64 = 50.0;
/// Clip range of a probability moved by a playbook offset.
pub const OFFSET_CLIP: (f64, f64) = (0.01, 0.99);
/// Prior weight `k0` of the level correction below `cal_min_cases` pooled cases: weight `n / (n + k0)` (docs/07 §7.2).
pub const LEVEL_PRIOR_CASES: f64 = 20.0;

/// Level correction of an `Uncalibrated` probability (docs/07 §7.2, WP-47): with `0 < n < cal_min_cases` pooled
/// cases, `p = clip(p_raw + w0·δ0, 0.01, 0.99)`, `δ0 = ȳ − mean(p_raw)`, `w0 = n / (n + k0)`. Fitted at a
/// session open with the maps, frozen for the session.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelCorrection {
    /// Pooled resolved, entered cases behind it (`n`).
    pub n: u32,
    /// `δ0`: the observed target rate minus the mean raw probability of those cases.
    pub delta: f64,
    /// `w0 = n / (n + k0)`, `k0` = [`LEVEL_PRIOR_CASES`].
    pub weight: f64,
}

impl LevelCorrection {
    /// The correction of `n` cases with observed rate `y_bar` whose raw probabilities average `raw_mean`.
    pub fn new(n: u32, y_bar: f64, raw_mean: f64) -> Self {
        let nf = f64::from(n);
        Self {
            n,
            delta: y_bar - raw_mean,
            weight: nf / (nf + LEVEL_PRIOR_CASES),
        }
    }

    /// The shift `w0·δ0` it adds to a raw probability.
    pub fn shift(&self) -> f64 {
        self.weight * self.delta
    }
}

/// Empirical-Bayes offset of one playbook on the pooled map (docs/07 §7.2): fitted at a session open for a
/// strategy with `0 < n < cal_full_cases` cases while the pooled map is in use, frozen for the session.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaybookOffset {
    /// The playbook's own resolved, entered cases (`n_s`).
    pub n: u32,
    /// `δ_s`: the playbook's observed target rate minus the mean pooled probability of its cases.
    pub delta: f64,
    /// `w_s = n_s / (n_s + k)`, `k` = [`OFFSET_PRIOR_CASES`].
    pub weight: f64,
}

impl PlaybookOffset {
    /// The offset of `n` cases with observed rate `y_bar` whose pooled probabilities average `pooled_mean`.
    pub fn new(n: u32, y_bar: f64, pooled_mean: f64) -> Self {
        let nf = f64::from(n);
        Self {
            n,
            delta: y_bar - pooled_mean,
            weight: nf / (nf + OFFSET_PRIOR_CASES),
        }
    }
}

/// One resolved plan that entered: its strategy, raw `P(target)` and whether the target was hit.
#[derive(Debug, Clone, PartialEq)]
pub struct CalCase {
    /// Strategy id.
    pub strategy: String,
    /// Raw probability stated when the plan was proposed.
    pub p_raw: f64,
    /// True if the outcome was `Target`.
    pub hit: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Fitted {
    map: IsotonicMap,
    merged: IsotonicMap,
    n: u32,
}

impl Fitted {
    fn new(pairs: &mut [(f64, f64)], block_min: u32) -> Self {
        let map = isotonic_fit(pairs);
        let merged = map.merged(block_min);
        let n = map.n();
        Self { map, merged, n }
    }

    /// Wilson interval of the merged block containing `p_raw`.
    fn interval(&self, p_raw: f64) -> (f64, f64) {
        self.merged.block_index(p_raw).map_or((0.0, 1.0), |i| {
            let b = self.merged.blocks[i];
            wilson(b.sum_y.round() as u32, b.n, Z90)
        })
    }
}

/// Isotonic maps per strategy and pooled, plus the day-type temperature; fitted at a session open, frozen for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Calibrator {
    min_cases: u32,
    full_cases: u32,
    shrink_k: f64,
    block_min: u32,
    pooled: Option<Fitted>,
    per_strategy: BTreeMap<String, Fitted>,
    offsets: BTreeMap<String, PlaybookOffset>,
    level: Option<LevelCorrection>,
    base_rate: f64,
    temperature: TemperatureFit,
}

impl Calibrator {
    /// A calibrator with no resolved cases: every probability is `Uncalibrated`.
    pub fn new(cfg: &SiddhiConfig) -> Self {
        Self {
            min_cases: cfg.cal_min_cases,
            full_cases: cfg.cal_full_cases.max(1),
            shrink_k: cfg.cal_shrink_k,
            block_min: cfg.cal_block_min.max(1),
            pooled: None,
            per_strategy: BTreeMap::new(),
            offsets: BTreeMap::new(),
            level: None,
            base_rate: 0.5,
            temperature: TemperatureFit::default_for(cfg.day_temperature),
        }
    }

    /// Fits the pooled map, a map per strategy with at least `cal_full_cases` cases, and an offset per strategy
    /// with fewer (see [`PlaybookOffset`]), from resolved, entered cases (non-finite `p_raw` ignored).
    ///
    /// An offset is fitted only while the pooled map is in use (`cal_min_cases` or more pooled cases); `δ_s` is
    /// measured against the pooled probability as stated, i.e. the shrunk value while the pooled map is `Shrunk`.
    pub fn fit(cfg: &SiddhiConfig, cases: &[CalCase]) -> Self {
        let mut c = Self::new(cfg);
        let mut all: Vec<(f64, f64)> = Vec::with_capacity(cases.len());
        let mut by: BTreeMap<&str, Vec<(f64, f64)>> = BTreeMap::new();
        for k in cases.iter().filter(|k| k.p_raw.is_finite()) {
            let y = if k.hit { 1.0 } else { 0.0 };
            all.push((k.p_raw, y));
            by.entry(k.strategy.as_str()).or_default().push((k.p_raw, y));
        }
        if !all.is_empty() {
            let nf = all.len() as f64;
            c.base_rate = all.iter().map(|p| p.1).sum::<f64>() / nf;
            if (all.len() as u32) < c.min_cases {
                let raw_mean = all.iter().map(|p| p.0.clamp(0.0, 1.0)).sum::<f64>() / nf;
                c.level = Some(LevelCorrection::new(all.len() as u32, c.base_rate, raw_mean));
            }
            c.pooled = Some(Fitted::new(&mut all, c.block_min));
        }
        let pooled_in_use = c.pooled.as_ref().filter(|f| f.n >= c.min_cases).cloned();
        for (s, mut v) in by {
            let n_s = v.len() as u32;
            if n_s >= c.full_cases {
                c.per_strategy
                    .insert(s.to_owned(), Fitted::new(&mut v, c.block_min));
            } else if let Some(f) = &pooled_in_use {
                let nf = f64::from(n_s);
                let y_bar = v.iter().map(|p| p.1).sum::<f64>() / nf;
                let pooled_mean = v
                    .iter()
                    .map(|p| c.pooled_prob(f, p.0.clamp(0.0, 1.0)).0)
                    .sum::<f64>()
                    / nf;
                c.offsets
                    .insert(s.to_owned(), PlaybookOffset::new(n_s, y_bar, pooled_mean));
            }
        }
        c
    }

    /// The playbook offsets of this session, by strategy id.
    pub fn offsets(&self) -> &BTreeMap<String, PlaybookOffset> {
        &self.offsets
    }

    /// The level correction of this session: `Some` while the pooled set has `0 < n < cal_min_cases` cases.
    pub fn level(&self) -> Option<LevelCorrection> {
        self.level
    }

    /// `(p, lo, hi, status)` of a calibrated map with `n ≥ cal_min_cases` cases, the interval not yet clipped.
    fn pooled_prob(&self, f: &Fitted, raw: f64) -> (f64, f64, f64, CalibrationStatus) {
        let iso = f.map.eval(raw);
        let (wlo, whi) = f.interval(raw);
        if f.n < self.full_cases {
            let nf = f64::from(f.n);
            let p = (nf * iso + self.shrink_k * self.base_rate) / (nf + self.shrink_k);
            let widen = (f64::from(self.full_cases) / nf).sqrt();
            let centre = f64::midpoint(wlo, whi);
            let lo = p - (centre - wlo) * widen;
            let hi = p + (whi - centre) * widen;
            (p, lo, hi, CalibrationStatus::Shrunk)
        } else {
            (iso, wlo, whi, CalibrationStatus::Calibrated)
        }
    }

    /// Overall frequency of `Target` among the cases (`p̄`); 0.5 with no cases.
    pub fn base_rate(&self) -> f64 {
        self.base_rate
    }

    /// The day-type temperature in use.
    pub fn temperature(&self) -> TemperatureFit {
        self.temperature
    }

    /// Replaces the day-type temperature (see [`fit_day_temperature`]).
    pub fn set_temperature(&mut self, t: TemperatureFit) {
        self.temperature = t;
    }

    /// The calibrated `P(target)` of a plan of `strategy` with raw probability `p_raw` (docs/07 §7.2 table).
    ///
    /// Below `cal_min_cases` pooled cases the status is `Uncalibrated` and `p = clip(p_raw + w0·δ0, 0.01, 0.99)`
    /// (the level correction, `p = p_raw` with no case), `lo`/`hi` = `p ∓ 0.15` clipped to `[0.01, 0.99]`.
    ///
    /// The strategy's own map is used once it has `cal_full_cases` cases, otherwise the pooled map moved by the
    /// strategy's offset if it has one: `p = clip(p_pool + w·δ, 0.01, 0.99)`, the pooled interval shifted by the
    /// same amount and widened by `(1 − w)·|δ|` on each side; status and `n` stay the pooled ones. Intervals are
    /// widened where needed so that `lo ≤ p ≤ hi` always holds.
    pub fn calibrate(&self, strategy: &str, p_raw: f64) -> Prob {
        let raw = if p_raw.is_finite() {
            p_raw.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let own = self.per_strategy.get(strategy);
        let fitted = own.or(self.pooled.as_ref());
        let n = fitted.map_or(0, |f| f.n);
        let Some(f) = fitted.filter(|_| n >= self.min_cases) else {
            let p = match self.level {
                Some(l) => (raw + l.shift()).clamp(UNCALIBRATED_CLIP.0, UNCALIBRATED_CLIP.1),
                None => raw,
            };
            let (lo, hi) = (
                (p - UNCALIBRATED_HALF).max(UNCALIBRATED_CLIP.0).min(p),
                (p + UNCALIBRATED_HALF).min(UNCALIBRATED_CLIP.1).max(p),
            );
            return Prob {
                p,
                raw,
                lo,
                hi,
                status: CalibrationStatus::Uncalibrated,
                n,
            };
        };
        let (mut p, mut lo, mut hi, status) = self.pooled_prob(f, raw);
        if own.is_none()
            && let Some(o) = self.offsets.get(strategy)
        {
            let q = (p + o.weight * o.delta).clamp(OFFSET_CLIP.0, OFFSET_CLIP.1);
            let extra = (1.0 - o.weight) * o.delta.abs();
            lo += q - p - extra;
            hi += q - p + extra;
            p = q;
        }
        Prob {
            p,
            raw,
            lo: lo.max(0.0).min(p),
            hi: hi.min(1.0).max(p),
            status,
            n,
        }
    }
}

#[cfg(test)]
mod tests;
