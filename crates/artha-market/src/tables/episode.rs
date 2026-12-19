//! Multi-day episode table (docs/05 §3).
//!
//! | Episode | Duration (sessions) | Daily drift (× daily idiosyncratic σ) | Volatility × | Volume × | Next |
//! |---|---|---|---|---|---|
//! | Neutral | geometric, mean 12 | 0 | 1.00 | 1.0 | Rally 0.28, Selloff 0.22, Consolidation 0.35, Bottom 0.15 — Rally × trend-up tilt, Selloff × trend-down tilt, renormalised |
//! | Rally | uniform 3–9 | +0.35 | 1.15 | 1.4 | BlowOff 0.25, Consolidation 0.35, Neutral 0.40 |
//! | BlowOff | 1 | −1.2, after a gap up of 0.8–2.0 σ | 2.00 | 3.0 | Selloff 1.0 |
//! | Selloff | uniform 2–7 | −0.40 | 1.30 | 1.5 | Bottom 0.40, Neutral 0.60 |
//! | Bottom | uniform 3–8 | +0.05 | 0.85 | 0.9 | Rally 0.50, Neutral 0.50 |
//! | Consolidation | uniform 5–15 | 0 | from 1.0 falling linearly to 0.55 | 0.7 | Rally 0.45 (first day is a breakout: volume × 2.5, gap or TrendUp forced with probability 0.7), Selloff 0.20, Neutral 0.35 |

use artha_core::inference::PatternKind;

/// How an episode's length is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Duration {
    /// Geometric number of sessions with this mean.
    Geometric(f64),
    /// Uniform integer number of sessions in `[lo, hi]`.
    Uniform(u32, u32),
}

/// One row of the episode table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EpisodeRow {
    /// The episode.
    pub kind: PatternKind,
    /// Length distribution.
    pub duration: Duration,
    /// Daily drift in units of the day's idiosyncratic σ.
    pub drift: f64,
    /// Volatility multiplier at the start of the episode.
    pub vol_start: f64,
    /// Volatility multiplier on the last day (equal to `vol_start` except for Consolidation).
    pub vol_end: f64,
    /// Volume multiplier.
    pub volume: f64,
    /// Next-episode weights.
    pub next: &'static [(PatternKind, f64)],
}

use PatternKind as P;

/// The six rows.
pub const ROWS: [EpisodeRow; 6] = [
    EpisodeRow {
        kind: P::Neutral,
        duration: Duration::Geometric(12.0),
        drift: 0.0,
        vol_start: 1.0,
        vol_end: 1.0,
        volume: 1.0,
        next: &[
            (P::Rally, 0.28),
            (P::Selloff, 0.22),
            (P::Consolidation, 0.35),
            (P::Bottom, 0.15),
        ],
    },
    EpisodeRow {
        kind: P::Rally,
        duration: Duration::Uniform(3, 9),
        drift: 0.35,
        vol_start: 1.15,
        vol_end: 1.15,
        volume: 1.4,
        next: &[(P::BlowOff, 0.25), (P::Consolidation, 0.35), (P::Neutral, 0.40)],
    },
    EpisodeRow {
        kind: P::BlowOff,
        duration: Duration::Uniform(1, 1),
        drift: -1.2,
        vol_start: 2.0,
        vol_end: 2.0,
        volume: 3.0,
        next: &[(P::Selloff, 1.0)],
    },
    EpisodeRow {
        kind: P::Selloff,
        duration: Duration::Uniform(2, 7),
        drift: -0.40,
        vol_start: 1.30,
        vol_end: 1.30,
        volume: 1.5,
        next: &[(P::Bottom, 0.40), (P::Neutral, 0.60)],
    },
    EpisodeRow {
        kind: P::Bottom,
        duration: Duration::Uniform(3, 8),
        drift: 0.05,
        vol_start: 0.85,
        vol_end: 0.85,
        volume: 0.9,
        next: &[(P::Rally, 0.50), (P::Neutral, 0.50)],
    },
    EpisodeRow {
        kind: P::Consolidation,
        duration: Duration::Uniform(5, 15),
        drift: 0.0,
        vol_start: 1.0,
        vol_end: 0.55,
        volume: 0.7,
        next: &[(P::Rally, 0.45), (P::Selloff, 0.20), (P::Neutral, 0.35)],
    },
];

/// BlowOff gap up, in units of the day's idiosyncratic σ: `U(0.8, 2.0)`.
pub const BLOWOFF_GAP: (f64, f64) = (0.8, 2.0);
/// Volume multiplier on the breakout day (first Rally day after a Consolidation).
pub const BREAKOUT_VOLUME: f64 = 2.5;
/// Probability that the breakout day forces a gap up or a TrendUp day.
pub const BREAKOUT_FORCE_P: f64 = 0.7;

/// The row of an episode; day types (not episodes) fall back to Neutral.
pub fn row(kind: PatternKind) -> &'static EpisodeRow {
    match kind {
        P::Rally => &ROWS[1],
        P::BlowOff => &ROWS[2],
        P::Selloff => &ROWS[3],
        P::Bottom => &ROWS[4],
        P::Consolidation => &ROWS[5],
        _ => &ROWS[0],
    }
}

/// Volatility multiplier on day `day` (from 0) of an episode of `len` sessions.
pub fn vol_multiplier(kind: PatternKind, day: u16, len: u16) -> f64 {
    let r = row(kind);
    if len <= 1 {
        return r.vol_start;
    }
    let f = f64::from(day.min(len - 1)) / f64::from(len - 1);
    r.vol_start + (r.vol_end - r.vol_start) * f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_weights_sum_to_one() {
        for r in &ROWS {
            let s: f64 = r.next.iter().map(|(_, w)| w).sum();
            assert!((s - 1.0).abs() < 1e-12, "{:?}", r.kind);
            assert_eq!(row(r.kind).kind, r.kind);
        }
    }

    #[test]
    fn consolidation_volatility_falls_linearly() {
        assert!((vol_multiplier(P::Consolidation, 0, 11) - 1.0).abs() < 1e-12);
        assert!((vol_multiplier(P::Consolidation, 10, 11) - 0.55).abs() < 1e-12);
        assert!((vol_multiplier(P::Consolidation, 5, 11) - 0.775).abs() < 1e-12);
        assert!((vol_multiplier(P::Rally, 3, 5) - 1.15).abs() < 1e-12);
    }
}
