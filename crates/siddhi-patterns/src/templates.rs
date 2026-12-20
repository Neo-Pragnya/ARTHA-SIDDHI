//! The day-type template bank (docs/07 §4.2): 81 drift shapes on the 5-minute grid.
//!
//! Each template is a path `m(τ)` in units of `sigma_day`, sampled at the 79 grid points
//! `τ_j = j/78`. Its per-step derivative `m′_j = (m(τ_j) − m(τ_{j−1}))/Δ` and the half-squared term
//! `½·m′_j²·Δ` are precomputed once, so the filter's per-bar update is one multiply-add per template.

use artha_core::inference::{PatternKind, TemplateFit};
use std::sync::LazyLock;

/// Five-minute steps in a full regular session (390 / 5).
pub const STEPS: usize = 78;
/// Minutes per step.
pub const STEP_MINUTES: u16 = 5;
/// Step length as a session fraction, `Δ = 5/390`.
pub const DELTA: f64 = 1.0 / STEPS as f64;

/// Trend amplitudes `A` (docs/07 §4.2).
const TREND_AMPS: [f64; 4] = [0.8, 1.4, 2.0, 2.8];
/// Spike / plunge amplitudes `A`.
const SPIKE_AMPS: [f64; 3] = [1.2, 2.0, 3.0];
/// Spike / plunge peak times `τ_p`.
const SPIKE_PEAKS: [f64; 3] = [0.05, 0.10, 0.18];
/// Spike / plunge fade widths `δ`.
const SPIKE_WIDTHS: [f64; 2] = [0.25, 0.45];
/// Spike / plunge retained fractions `ρ`.
const SPIKE_RETAIN: [f64; 2] = [0.0, 0.3];

/// One drift template with its precomputed grid tables.
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    /// Day type the template belongs to.
    pub kind: PatternKind,
    /// Signed amplitude `A`, in units of `sigma_day` (negative for TrendDown and PlungeRecover).
    pub amplitude: f64,
    /// Peak (or trough) time `τ_p`, for SpikeFade and PlungeRecover.
    pub peak_tau: Option<f64>,
    /// Fade width `δ`, for SpikeFade and PlungeRecover.
    pub width: Option<f64>,
    /// Retained fraction `ρ`, for SpikeFade and PlungeRecover.
    pub retrace: Option<f64>,
    /// `m(τ_j)` for `j = 0..=78`, in units of `sigma_day`.
    pub path: [f64; STEPS + 1],
    /// `m′_j` for steps `j = 1..=78` stored at index `j − 1`, in `sigma_day` per session.
    pub deriv: [f64; STEPS],
    /// `½·m′_j²·Δ` for the same steps.
    pub half_sq: [f64; STEPS],
}

impl Template {
    fn build(
        kind: PatternKind,
        amplitude: f64,
        peak: Option<(f64, f64, f64)>,
        shape: impl Fn(f64) -> f64,
    ) -> Self {
        let mut path = [0.0; STEPS + 1];
        for (j, m) in path.iter_mut().enumerate() {
            *m = shape(j as f64 * DELTA);
        }
        let mut deriv = [0.0; STEPS];
        let mut half_sq = [0.0; STEPS];
        for j in 0..STEPS {
            let d = (path[j + 1] - path[j]) / DELTA;
            deriv[j] = d;
            half_sq[j] = 0.5 * d * d * DELTA;
        }
        Self {
            kind,
            amplitude,
            peak_tau: peak.map(|p| p.0),
            width: peak.map(|p| p.1),
            retrace: peak.map(|p| p.2),
            path,
            deriv,
            half_sq,
        }
    }

    /// The template's value `m(τ)` at session fraction `tau` (exact, not interpolated from the grid).
    pub fn value_at(&self, tau: f64) -> f64 {
        match (self.peak_tau, self.width, self.retrace) {
            (Some(tp), Some(w), Some(r)) => spike_shape(self.amplitude, tp, w, r, tau),
            _ => self.amplitude * tau.clamp(0.0, 1.0),
        }
    }

    /// The template as a [`TemplateFit`] carrying `llr`; amplitudes are reported unsigned.
    pub fn fit(&self, llr: f64) -> TemplateFit {
        TemplateFit {
            kind: self.kind,
            amplitude: self.amplitude.abs(),
            peak_tau: self.peak_tau,
            width: self.width,
            retrace: self.retrace,
            llr,
        }
    }
}

/// Linear to `a` at `tp`, linear to `r·a` at `tp + w`, flat after.
fn spike_shape(a: f64, tp: f64, w: f64, r: f64, tau: f64) -> f64 {
    let tau = tau.clamp(0.0, 1.0);
    if tau <= tp {
        a * tau / tp
    } else if tau <= tp + w {
        a + (r * a - a) * (tau - tp) / w
    } else {
        r * a
    }
}

/// The full bank in a fixed order, with each class's templates contiguous.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateBank {
    /// Templates, grouped by class in `PatternKind::INTRADAY` order.
    pub templates: Vec<Template>,
    /// Index range of each class's templates, in `PatternKind::INTRADAY` order.
    pub ranges: [std::ops::Range<usize>; 5],
}

impl TemplateBank {
    /// Builds the docs/07 §4.2 bank: 36 SpikeFade, 4 TrendUp, 36 PlungeRecover, 4 TrendDown, 1 Range.
    pub fn standard() -> Self {
        let mut templates = Vec::with_capacity(81);
        let mut ranges: [std::ops::Range<usize>; 5] = Default::default();
        for (ci, kind) in PatternKind::INTRADAY.iter().enumerate() {
            let start = templates.len();
            match kind {
                PatternKind::SpikeFade | PatternKind::PlungeRecover => {
                    let sign = if *kind == PatternKind::SpikeFade {
                        1.0
                    } else {
                        -1.0
                    };
                    for &a in &SPIKE_AMPS {
                        for &tp in &SPIKE_PEAKS {
                            for &w in &SPIKE_WIDTHS {
                                for &r in &SPIKE_RETAIN {
                                    let amp = sign * a;
                                    templates.push(Template::build(*kind, amp, Some((tp, w, r)), |t| {
                                        spike_shape(amp, tp, w, r, t)
                                    }));
                                }
                            }
                        }
                    }
                }
                PatternKind::TrendUp | PatternKind::TrendDown => {
                    let sign = if *kind == PatternKind::TrendUp { 1.0 } else { -1.0 };
                    for &a in &TREND_AMPS {
                        let amp = sign * a;
                        templates.push(Template::build(*kind, amp, None, |t| amp * t));
                    }
                }
                _ => templates.push(Template::build(PatternKind::Range, 0.0, None, |_| 0.0)),
            }
            ranges[ci] = start..templates.len();
        }
        Self { templates, ranges }
    }

    /// Number of templates (81).
    pub fn len(&self) -> usize {
        self.templates.len()
    }

    /// Always false for the standard bank.
    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }
}

/// The standard bank, built once.
pub static BANK: LazyLock<TemplateBank> = LazyLock::new(TemplateBank::standard);

/// Position of a day type in `PatternKind::INTRADAY`, or `None` for an episode kind.
pub fn intraday_index(kind: PatternKind) -> Option<usize> {
    PatternKind::INTRADAY.iter().position(|k| *k == kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bank_has_the_documented_counts() {
        let b = &*BANK;
        assert_eq!(b.len(), 81);
        let counts: Vec<usize> = b.ranges.iter().map(std::iter::ExactSizeIterator::len).collect();
        assert_eq!(counts, vec![36, 4, 36, 4, 1]);
        for (ci, r) in b.ranges.iter().enumerate() {
            assert!(
                b.templates[r.clone()]
                    .iter()
                    .all(|t| t.kind == PatternKind::INTRADAY[ci])
            );
        }
    }

    #[test]
    fn derivatives_integrate_back_to_the_path() {
        for t in &BANK.templates {
            let total: f64 = t.deriv.iter().sum::<f64>() * DELTA;
            assert!((total - t.path[STEPS]).abs() < 1e-12);
            assert!((t.path[STEPS] - t.value_at(1.0)).abs() < 1e-12);
            for j in 0..STEPS {
                assert!((t.half_sq[j] - 0.5 * t.deriv[j].powi(2) * DELTA).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn spike_shape_hits_its_knots() {
        let t = BANK.templates.iter().find(|t| {
            t.kind == PatternKind::SpikeFade
                && t.amplitude == 2.0
                && t.peak_tau == Some(0.10)
                && t.width == Some(0.25)
                && t.retrace == Some(0.3)
        });
        let t = t.unwrap();
        assert!((t.value_at(0.10) - 2.0).abs() < 1e-12);
        assert!((t.value_at(0.35) - 0.6).abs() < 1e-12);
        assert!((t.value_at(0.9) - 0.6).abs() < 1e-12);
        let p = BANK
            .templates
            .iter()
            .find(|p| p.kind == PatternKind::PlungeRecover)
            .unwrap();
        assert!(p.value_at(p.peak_tau.unwrap()) < 0.0);
        assert!(p.fit(1.0).amplitude > 0.0);
    }
}
