//! Catalyst table (docs/05 §8).
//!
//! | Kind | Weight | Credibility | Sentiment |
//! |---|---|---|---|
//! | Earnings | 0.30 | U(0.6, 0.95) | U(−1, 1) |
//! | Guidance | 0.10 | U(0.6, 0.95) | U(−1, 1) |
//! | Regulatory | 0.10 | U(0.6, 0.95) | U(−1, 1) |
//! | Contract | 0.15 | U(0.6, 0.95) | U(−1, 1) |
//! | Analyst | 0.15 | U(0.6, 0.95) | U(−1, 1) |
//! | Offering | 0.08 | U(0.6, 0.95) | U(−1, −0.3) |
//! | Promotion | 0.12 | U(0.05, 0.30) | U(0.4, 1) |
//!
//! Publication: 60% the previous evening (16:05–20:00 ET), 40% that morning (07:00–09:00 ET).
//! Catalyst gap: `sign(sentiment) · U(2, 6) · σ_i`. Volume × 3 and volatility × 1.8 on the day.

use artha_core::market::CatalystKind;

/// Kinds and their arrival weights.
pub const KINDS: [(CatalystKind, f64); 7] = [
    (CatalystKind::Earnings, 0.30),
    (CatalystKind::Guidance, 0.10),
    (CatalystKind::Regulatory, 0.10),
    (CatalystKind::Contract, 0.15),
    (CatalystKind::Analyst, 0.15),
    (CatalystKind::Offering, 0.08),
    (CatalystKind::Promotion, 0.12),
];

/// Credibility range of a kind.
pub fn credibility(kind: CatalystKind) -> (f64, f64) {
    match kind {
        CatalystKind::Promotion => (0.05, 0.30),
        _ => (0.6, 0.95),
    }
}

/// Sentiment range of a kind.
pub fn sentiment(kind: CatalystKind) -> (f64, f64) {
    match kind {
        CatalystKind::Offering => (-1.0, -0.3),
        CatalystKind::Promotion => (0.4, 1.0),
        _ => (-1.0, 1.0),
    }
}

/// Probability that the item is published the previous evening.
pub const EVENING_P: f64 = 0.6;
/// Evening publication window, minutes after midnight ET (16:05–20:00).
pub const EVENING_WINDOW: (u32, u32) = (16 * 60 + 5, 20 * 60);
/// Morning publication window, minutes after midnight ET (07:00–09:00).
pub const MORNING_WINDOW: (u32, u32) = (7 * 60, 9 * 60);
/// Catalyst gap in units of the baseline daily σ: `U(2, 6)`.
pub const GAP_SIGMAS: (f64, f64) = (2.0, 6.0);
/// Volatility multiplier on a catalyst day.
pub const VOL_MULT: f64 = 1.8;
/// Volume multiplier on a catalyst day.
pub const VOLUME_MULT: f64 = 3.0;

/// Headline templates: `{name}` is the symbol's display name. Two per kind and sentiment sign.
pub fn headlines(kind: CatalystKind, positive: bool) -> [&'static str; 2] {
    use CatalystKind as K;
    match (kind, positive) {
        (K::Earnings, true) => [
            "{name} reports quarterly results above its guidance",
            "{name} posts record quarterly revenue",
        ],
        (K::Earnings, false) => [
            "{name} reports quarterly results below its guidance",
            "{name} misses quarterly revenue estimates",
        ],
        (K::Guidance, true) => [
            "{name} raises its full-year outlook",
            "{name} lifts margin guidance",
        ],
        (K::Guidance, false) => [
            "{name} cuts its full-year outlook",
            "{name} lowers margin guidance",
        ],
        (K::Regulatory, true) => [
            "{name} receives regulatory approval for its main product",
            "Regulator closes review of {name} without action",
        ],
        (K::Regulatory, false) => [
            "Regulator opens a review of {name}",
            "{name} receives a regulatory warning letter",
        ],
        (K::Contract, true) => [
            "{name} wins a multi-year supply contract",
            "{name} signs a large services agreement",
        ],
        (K::Contract, false) => [
            "{name} loses a major customer contract",
            "{name} contract award is withdrawn",
        ],
        (K::Analyst, true) => [
            "Synthetic analyst upgrades {name}",
            "Synthetic analyst raises target on {name}",
        ],
        (K::Analyst, false) => [
            "Synthetic analyst downgrades {name}",
            "Synthetic analyst cuts target on {name}",
        ],
        (K::Offering, _) => [
            "{name} announces a share offering",
            "{name} files to sell additional shares",
        ],
        (K::Promotion, _) => [
            "Newsletter calls {name} the next big winner",
            "Sponsored note: {name} could multiply soon",
        ],
        (K::Other, _) => [
            "{name} issues a corporate update",
            "{name} schedules an investor call",
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_sum_to_one_and_headlines_carry_the_name() {
        assert!((KINDS.iter().map(|(_, w)| w).sum::<f64>() - 1.0).abs() < 1e-12);
        for (k, _) in KINDS {
            for pos in [true, false] {
                for h in headlines(k, pos) {
                    assert!(h.contains("{name}"));
                }
            }
        }
    }
}
