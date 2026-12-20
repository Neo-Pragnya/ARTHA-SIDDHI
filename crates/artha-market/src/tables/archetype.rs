//! Universe archetype table (docs/05 §6).
//!
//! | Archetype | Count (of 200) | Price | Float (shares) | ADV (shares) | Idiosyncratic vol (annual) | Spread (bps) | `λ_J` | No-trade minute probability |
//! |---|---|---|---|---|---|---|---|---|
//! | IndexEtf (benchmark `ZMKT`) | 1 | 400 | — | 60M | 0 (β = 1 exactly) | 0.5 | 0 | 0 |
//! | LargeCap | 60 | 50–500 | 1–5B | 8–30M | 14–26% | 1.5 | 0.15 | 0 |
//! | MidCap | 70 | 20–120 | 100–500M | 2–10M | 22–40% | 3 | 0.25 | 0 |
//! | SmallCap | 45 | 8–40 | 20–100M | 0.5–3M | 35–65% | 8 | 0.35 | 0.03 |
//! | MicroCap | 18 | 2–10 | 8–40M | 0.2–2M | 55–95% | 30 | 0.50 | 0.15 |
//! | NanoCap | 6 | 0.5–3 | 2–10M | 0.1–1M | 90–150% | 120 | 0.80 | 0.35 |
//!
//! Ranges are drawn log-uniformly. Counts scale proportionally for other universe sizes (largest
//! remainder; the benchmark is always one).

use artha_core::market::Archetype;

/// One row of the archetype table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArchetypeRow {
    /// The archetype.
    pub archetype: Archetype,
    /// Count in a 200-symbol universe.
    pub count: u32,
    /// Initial price range, dollars.
    pub price: (f64, f64),
    /// Free float range, shares.
    pub float: (f64, f64),
    /// Average daily volume range, shares.
    pub adv: (f64, f64),
    /// Annual idiosyncratic volatility range (fraction).
    pub vol: (f64, f64),
    /// Quoted spread, basis points.
    pub spread_bps: f64,
    /// Jump arrivals per session.
    pub jump_rate: f64,
    /// Probability that a minute has no trades.
    pub no_trade_p: f64,
}

/// The benchmark row.
pub const BENCHMARK: ArchetypeRow = ArchetypeRow {
    archetype: Archetype::IndexEtf,
    count: 1,
    price: (400.0, 400.0),
    float: (1.0e9, 1.0e9),
    adv: (60.0e6, 60.0e6),
    vol: (0.0, 0.0),
    spread_bps: 0.5,
    jump_rate: 0.0,
    no_trade_p: 0.0,
};

/// The non-benchmark rows, largest first.
pub const ROWS: [ArchetypeRow; 5] = [
    ArchetypeRow {
        archetype: Archetype::LargeCap,
        count: 60,
        price: (50.0, 500.0),
        float: (1.0e9, 5.0e9),
        adv: (8.0e6, 30.0e6),
        vol: (0.14, 0.26),
        spread_bps: 1.5,
        jump_rate: 0.15,
        no_trade_p: 0.0,
    },
    ArchetypeRow {
        archetype: Archetype::MidCap,
        count: 70,
        price: (20.0, 120.0),
        float: (100.0e6, 500.0e6),
        adv: (2.0e6, 10.0e6),
        vol: (0.22, 0.40),
        spread_bps: 3.0,
        jump_rate: 0.25,
        no_trade_p: 0.0,
    },
    ArchetypeRow {
        archetype: Archetype::SmallCap,
        count: 45,
        price: (8.0, 40.0),
        float: (20.0e6, 100.0e6),
        adv: (0.5e6, 3.0e6),
        vol: (0.35, 0.65),
        spread_bps: 8.0,
        jump_rate: 0.35,
        no_trade_p: 0.03,
    },
    ArchetypeRow {
        archetype: Archetype::MicroCap,
        count: 18,
        price: (2.0, 10.0),
        float: (8.0e6, 40.0e6),
        adv: (0.2e6, 2.0e6),
        vol: (0.55, 0.95),
        spread_bps: 30.0,
        jump_rate: 0.50,
        no_trade_p: 0.15,
    },
    ArchetypeRow {
        archetype: Archetype::NanoCap,
        count: 6,
        price: (0.5, 3.0),
        float: (2.0e6, 10.0e6),
        adv: (0.1e6, 1.0e6),
        vol: (0.90, 1.50),
        spread_bps: 120.0,
        jump_rate: 0.80,
        no_trade_p: 0.35,
    },
];

/// The row of an archetype.
pub fn row(a: Archetype) -> &'static ArchetypeRow {
    ROWS.iter().find(|r| r.archetype == a).unwrap_or(&BENCHMARK)
}

/// Counts per row of [`ROWS`] for a universe of `n_symbols` including the benchmark
/// (largest-remainder rounding of the 200-symbol proportions; ties go to the larger archetype).
pub fn counts(n_symbols: u32) -> [u32; 5] {
    let rest = n_symbols.saturating_sub(1);
    let total: u32 = ROWS.iter().map(|r| r.count).sum();
    let mut out = [0u32; 5];
    let mut rems = [(0u64, 0usize); 5];
    let mut assigned = 0;
    for (i, r) in ROWS.iter().enumerate() {
        let num = u64::from(r.count) * u64::from(rest);
        out[i] = (num / u64::from(total)) as u32;
        assigned += out[i];
        rems[i] = (num % u64::from(total), i);
    }
    // Stable sort by remainder, descending; equal remainders keep table order.
    rems.sort_by_key(|r| std::cmp::Reverse(r.0));
    for (_, i) in rems.iter().take((rest - assigned) as usize) {
        out[*i] += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_scale() {
        assert_eq!(counts(200), [60, 70, 45, 18, 6]);
        assert_eq!(counts(1), [0; 5]);
        for n in [2, 7, 50, 101, 400, 1000] {
            assert_eq!(counts(n).iter().sum::<u32>(), n - 1, "n = {n}");
        }
        assert_eq!(counts(399), [120, 140, 90, 36, 12]);
    }
}
