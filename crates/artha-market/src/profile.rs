//! Intraday drift profiles (docs/05 §4): piecewise-linear `m(τ)` between knots drawn per day, in units
//! of the day's standard deviation.

use crate::rng::Draw;
use crate::tables::day_type as dt;
use artha_core::inference::PatternKind;

/// Most knots any profile has.
pub const MAX_KNOTS: usize = 5;

/// A drift profile: knots `(τ, m)` with `τ` strictly increasing from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Profile {
    knots: [(f64, f64); MAX_KNOTS],
    len: usize,
}

impl Profile {
    /// The flat profile `m ≡ 0` (Range days).
    pub const FLAT: Profile = Profile {
        knots: [(0.0, 0.0), (1.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)],
        len: 2,
    };

    /// A profile from knots (at most [`MAX_KNOTS`]; extra knots are ignored).
    pub fn from_knots(k: &[(f64, f64)]) -> Self {
        let mut knots = [(0.0, 0.0); MAX_KNOTS];
        let len = k.len().min(MAX_KNOTS);
        knots[..len].copy_from_slice(&k[..len]);
        Self { knots, len }
    }

    /// The knots.
    pub fn knots(&self) -> &[(f64, f64)] {
        &self.knots[..self.len]
    }

    /// The knots as an owned vector (truth labels).
    pub fn to_vec(&self) -> Vec<(f64, f64)> {
        self.knots().to_vec()
    }

    /// The profile with `m` negated (TrendDown from TrendUp, PlungeRecover from SpikeFade).
    #[must_use]
    pub fn mirrored(mut self) -> Self {
        for k in &mut self.knots[..self.len] {
            k.1 = -k.1;
        }
        self
    }

    /// The profile with `m` multiplied by `s` (the market's `drift_scale`; `s = 1` changes no bit).
    #[must_use]
    pub fn scaled(mut self, s: f64) -> Self {
        for k in &mut self.knots[..self.len] {
            k.1 *= s;
        }
        self
    }

    /// `m(τ)` by linear interpolation; constant beyond the last knot.
    pub fn value(&self, tau: f64) -> f64 {
        let k = self.knots();
        if tau <= k[0].0 {
            return k[0].1;
        }
        for w in k.windows(2) {
            let ((t0, m0), (t1, m1)) = (w[0], w[1]);
            if tau <= t1 {
                return if t1 > t0 {
                    m0 + (m1 - m0) * (tau - t0) / (t1 - t0)
                } else {
                    m1
                };
            }
        }
        k[self.len - 1].1
    }

    /// `m(1)`, the expected open-to-close move in units of σ.
    pub fn end(&self) -> f64 {
        self.value(1.0)
    }
}

/// Draws the profile of a day type. `upper_third` draws amplitudes from the upper third of their
/// range (the `day_type_gallery` script).
pub fn draw(day_type: PatternKind, d: &mut Draw, upper_third: bool) -> Profile {
    let amp = |d: &mut Draw, (lo, hi): (f64, f64)| {
        if upper_third {
            d.uniform(lo + (hi - lo) * 2.0 / 3.0, hi)
        } else {
            d.uniform(lo, hi)
        }
    };
    match day_type {
        PatternKind::TrendUp | PatternKind::TrendDown => {
            let a = amp(d, dt::TREND_AMPLITUDE);
            let p = if d.bernoulli(dt::PULLBACK_P) {
                let retrace = d.uniform(dt::PULLBACK_RETRACE.0, dt::PULLBACK_RETRACE.1);
                let start = d.uniform(dt::PULLBACK_START.0, dt::PULLBACK_START.1);
                let len = d.uniform(dt::PULLBACK_LEN.0, dt::PULLBACK_LEN.1);
                let m0 = a * start;
                Profile::from_knots(&[
                    (0.0, 0.0),
                    (start, m0),
                    (start + len, m0 * (1.0 - retrace)),
                    (1.0, a),
                ])
            } else {
                Profile::from_knots(&[(0.0, 0.0), (1.0, a)])
            };
            if day_type == PatternKind::TrendDown {
                p.mirrored()
            } else {
                p
            }
        }
        PatternKind::SpikeFade | PatternKind::PlungeRecover => {
            let a = amp(d, dt::SPIKE_AMPLITUDE);
            let tp = d.uniform(dt::SPIKE_PEAK.0, dt::SPIKE_PEAK.1);
            let tf = d.uniform(dt::SPIKE_FADE_END.0, dt::SPIKE_FADE_END.1);
            let rho = d.uniform(dt::SPIKE_RETAIN.0, dt::SPIKE_RETAIN.1);
            let p = Profile::from_knots(&[(0.0, 0.0), (tp, a), (tf, rho * a), (1.0, rho * a)]);
            if day_type == PatternKind::PlungeRecover {
                p.mirrored()
            } else {
                p
            }
        }
        _ => Profile::FLAT,
    }
}

/// Walks a profile forward in `τ`, returning the increment `m(τ) − m(τ_prev)` per call.
#[derive(Debug, Clone, Copy)]
pub struct Cursor {
    seg: usize,
    prev: f64,
}

impl Cursor {
    /// A cursor at `τ = 0`.
    pub fn new(p: &Profile) -> Self {
        Self {
            seg: 0,
            prev: p.knots[0].1,
        }
    }

    /// Advances to `tau` (non-decreasing between calls) and returns `m(tau) − m(previous tau)`.
    #[inline]
    pub fn step(&mut self, p: &Profile, tau: f64) -> f64 {
        let k = &p.knots[..p.len];
        while self.seg + 2 < k.len() && tau > k[self.seg + 1].0 {
            self.seg += 1;
        }
        let (t0, m0) = k[self.seg];
        let (t1, m1) = k[(self.seg + 1).min(k.len() - 1)];
        let m = if tau >= t1 {
            m1
        } else if t1 > t0 {
            m0 + (m1 - m0) * (tau - t0) / (t1 - t0)
        } else {
            m1
        };
        let inc = m - self.prev;
        self.prev = m;
        inc
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Stream;

    #[test]
    fn profiles_have_their_shape() {
        let mut d = Draw::new(3, Stream::Skeleton, 0, 0);
        for _ in 0..500 {
            let up = draw(PatternKind::TrendUp, &mut d, false);
            assert!((1.0..2.2).contains(&up.end()));
            let down = draw(PatternKind::TrendDown, &mut d, false);
            assert!((-2.2..=-1.0).contains(&down.end()));
            let sf = draw(PatternKind::SpikeFade, &mut d, false);
            let peak = sf.knots()[1];
            assert!(peak.0 >= 0.04 && peak.0 < 0.20 && peak.1 >= 1.2);
            let pr = draw(PatternKind::PlungeRecover, &mut d, true);
            assert!(pr.knots()[1].1 <= -(1.2 + 1.3 * 2.0 / 3.0) + 1e-12);
            assert_eq!(draw(PatternKind::Range, &mut d, false), Profile::FLAT);
            for p in [up, down, sf, pr] {
                let k = p.knots();
                assert_eq!(k[0], (0.0, 0.0));
                assert!((k[k.len() - 1].0 - 1.0).abs() < 1e-12);
                assert!(k.windows(2).all(|w| w[1].0 > w[0].0));
            }
        }
    }

    #[test]
    fn cursor_increments_sum_to_value() {
        let mut d = Draw::new(4, Stream::Skeleton, 0, 0);
        for kind in PatternKind::INTRADAY {
            for _ in 0..50 {
                let p = draw(kind, &mut d, false);
                let mut c = Cursor::new(&p);
                let mut acc = 0.0;
                for t in 0..390 {
                    let tau = f64::from(t + 1) / 390.0;
                    acc += c.step(&p, tau);
                    assert!((acc - p.value(tau)).abs() < 1e-9, "{kind:?} t={t}");
                }
            }
        }
    }
}
