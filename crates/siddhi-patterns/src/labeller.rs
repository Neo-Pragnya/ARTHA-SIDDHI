//! Retrospective full-day label from a completed session's 5-minute bars (docs/07 §4.4).

use artha_core::inference::PatternKind;
use artha_core::market::Bar;
use artha_core::time::Ts;

/// Latest minute of the high (low) for SpikeFade (PlungeRecover).
pub const EARLY_MINUTES: i64 = 90;
/// Minimum excursion from the open, in units of `sigma_day`.
pub const EXCURSION_SIGMA: f64 = 1.0;
/// Fraction of the excursion the close may keep for a fade or a recovery.
pub const KEEP_FRACTION: f64 = 0.4;
/// Minimum open-to-close move for a trend, in units of `sigma_day`.
pub const TREND_SIGMA: f64 = 0.8;
/// Close position in the day's range for TrendUp (TrendDown mirrors it at `1 − 0.70`).
pub const TREND_POS: f64 = 0.70;
/// Minimum Kaufman efficiency of the session for a trend.
pub const TREND_EFFICIENCY: f64 = 0.25;

/// The session summary the labeller's rules read; exposed for reports and tests.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SessionShape {
    /// Session open (the first bar's open).
    pub o: f64,
    /// Session high.
    pub h: f64,
    /// Session low.
    pub l: f64,
    /// Session close (the last bar's close).
    pub c: f64,
    /// Minutes from the first bar's open to the open of the first bar holding the high.
    pub t_high: i64,
    /// Same for the low.
    pub t_low: i64,
    /// Kaufman efficiency `|c − o| / Σ|Δclose|` over the open followed by every 5-minute close; 0 when flat.
    pub efficiency: f64,
}

impl SessionShape {
    /// Summarises the valid bars of `session_5m` (in time order; invalid bars are skipped); `None` when
    /// no bar is valid.
    pub fn of(session_5m: &[Bar]) -> Option<Self> {
        let mut bars = session_5m.iter().filter(|b| b.is_valid());
        let first = bars.next()?;
        let t0: Ts = first.ts;
        let mut s = SessionShape {
            o: first.o,
            h: first.h,
            l: first.l,
            c: first.c,
            t_high: 0,
            t_low: 0,
            efficiency: 0.0,
        };
        let mut path = (first.c - first.o).abs();
        for b in bars {
            if b.h > s.h {
                s.h = b.h;
                s.t_high = b.ts.minutes_since(t0);
            }
            if b.l < s.l {
                s.l = b.l;
                s.t_low = b.ts.minutes_since(t0);
            }
            path += (b.c - s.c).abs();
            s.c = b.c;
        }
        s.efficiency = if path > 0.0 { (s.c - s.o).abs() / path } else { 0.0 };
        Some(s)
    }
}

/// The retrospective day-type label of a completed session: the first matching rule of docs/07 §4.4
/// (SpikeFade, PlungeRecover, TrendUp, TrendDown), otherwise Range. `sigma_day` is the session-open
/// forecast of the open-to-close log-return standard deviation (a fraction). An empty session or an
/// unusable `sigma_day` gives Range. Uses only the completed session; never feeds the kernel's filters.
pub fn label_day(session_5m: &[Bar], sigma_day: f64) -> PatternKind {
    match SessionShape::of(session_5m) {
        Some(s) if sigma_day.is_finite() && sigma_day > 0.0 => label_shape(&s, sigma_day),
        _ => PatternKind::Range,
    }
}

/// The label rules applied to a [`SessionShape`].
pub fn label_shape(s: &SessionShape, sigma_day: f64) -> PatternKind {
    let scale = sigma_day * s.o;
    if s.t_high <= EARLY_MINUTES
        && (s.h - s.o) / scale >= EXCURSION_SIGMA
        && s.c <= s.o + KEEP_FRACTION * (s.h - s.o)
    {
        return PatternKind::SpikeFade;
    }
    if s.t_low <= EARLY_MINUTES
        && (s.o - s.l) / scale >= EXCURSION_SIGMA
        && s.c >= s.o - KEEP_FRACTION * (s.o - s.l)
    {
        return PatternKind::PlungeRecover;
    }
    let range = s.h - s.l;
    if range <= 0.0 {
        return PatternKind::Range;
    }
    let u = (s.c - s.o) / scale;
    let pos = (s.c - s.l) / range;
    if u >= TREND_SIGMA && pos >= TREND_POS && s.efficiency >= TREND_EFFICIENCY {
        return PatternKind::TrendUp;
    }
    if u <= -TREND_SIGMA && pos <= 1.0 - TREND_POS && s.efficiency >= TREND_EFFICIENCY {
        return PatternKind::TrendDown;
    }
    PatternKind::Range
}

#[cfg(test)]
mod tests {
    use super::*;
    use artha_core::time::Session;

    /// 78 bars from a close path (open = `o`); each bar spans its open and close plus `wick`.
    fn session(o: f64, closes: &[f64], wick: f64) -> Vec<Bar> {
        let mut prev = o;
        closes
            .iter()
            .enumerate()
            .map(|(i, &c)| {
                let b = Bar {
                    ts: Ts::from_millis(0).plus_minutes(5 * i as i64),
                    o: prev,
                    h: prev.max(c) + wick,
                    l: prev.min(c) - wick,
                    c,
                    v: 100.0,
                    vwap: f64::midpoint(prev, c),
                    n: 5,
                    session: Session::Regular,
                };
                prev = c;
                b
            })
            .collect()
    }

    /// Piecewise-linear closes through `(step, price)` knots, 78 steps.
    fn knots(o: f64, ks: &[(usize, f64)]) -> Vec<f64> {
        let mut out = Vec::with_capacity(78);
        let mut last = (0usize, o);
        for &(s, p) in ks {
            for j in (last.0 + 1)..=s {
                let f = (j - last.0) as f64 / (s - last.0) as f64;
                out.push(last.1 + f * (p - last.1));
            }
            last = (s, p);
        }
        out
    }

    const SIG: f64 = 0.02; // 2 % per day: 1 σ on a $100 open is $2.

    #[test]
    fn spike_fade_case() {
        // Up $3 by step 6 (minute 25), back to +$1 (≤ 0.4·3) at the close.
        let bars = session(100.0, &knots(100.0, &[(6, 103.0), (78, 101.0)]), 0.0);
        assert_eq!(label_day(&bars, SIG), PatternKind::SpikeFade);
        // Same shape with the high after minute 90 is not a spike.
        let late = session(100.0, &knots(100.0, &[(30, 103.0), (78, 101.0)]), 0.0);
        assert_ne!(label_day(&late, SIG), PatternKind::SpikeFade);
    }

    #[test]
    fn plunge_recover_case() {
        let bars = session(100.0, &knots(100.0, &[(10, 96.5), (78, 99.5)]), 0.0);
        assert_eq!(label_day(&bars, SIG), PatternKind::PlungeRecover);
    }

    #[test]
    fn trend_up_case() {
        let bars = session(100.0, &knots(100.0, &[(78, 103.0)]), 0.05);
        assert_eq!(label_day(&bars, SIG), PatternKind::TrendUp);
        // A move of 0.5 σ is not enough.
        let small = session(100.0, &knots(100.0, &[(78, 101.0)]), 0.05);
        assert_eq!(label_day(&small, SIG), PatternKind::Range);
    }

    #[test]
    fn trend_down_case() {
        let bars = session(100.0, &knots(100.0, &[(78, 97.0)]), 0.05);
        assert_eq!(label_day(&bars, SIG), PatternKind::TrendDown);
    }

    #[test]
    fn trend_needs_efficiency() {
        // Ends +$2 near the high but zig-zags ±$3 every bar: efficiency well below 0.25.
        let mut closes: Vec<f64> = (0..78).map(|j| if j % 2 == 0 { 99.0 } else { 101.5 }).collect();
        *closes.last_mut().unwrap() = 102.0;
        let bars = session(100.0, &closes, 0.0);
        let s = SessionShape::of(&bars).unwrap();
        assert!(s.efficiency < TREND_EFFICIENCY);
        assert_eq!(label_day(&bars, SIG), PatternKind::Range);
    }

    #[test]
    fn range_case_and_degenerate_inputs() {
        let bars = session(
            100.0,
            &knots(100.0, &[(20, 101.0), (50, 99.0), (78, 100.2)]),
            0.05,
        );
        assert_eq!(label_day(&bars, SIG), PatternKind::Range);
        assert_eq!(label_day(&[], SIG), PatternKind::Range);
        assert_eq!(label_day(&bars, 0.0), PatternKind::Range);
        let flat = session(100.0, &[100.0; 78], 0.0);
        assert_eq!(label_day(&flat, SIG), PatternKind::Range);
    }

    #[test]
    fn spike_rule_wins_over_trend_down() {
        // Early spike +$3, then closes −$2.5: both SpikeFade and TrendDown could match; first wins.
        let bars = session(100.0, &knots(100.0, &[(4, 103.0), (78, 97.5)]), 0.0);
        assert_eq!(label_day(&bars, SIG), PatternKind::SpikeFade);
    }
}
