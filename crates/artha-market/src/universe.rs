//! The synthetic universe (docs/05 §6): symbol attributes from the `Universe` stream.
//!
//! Symbol 0 is the benchmark `ZMKT`. Archetypes are shuffled over ids 1… so that ids carry no size
//! information. Tickers are `Z` plus three letters from a bijection of the index onto `AAA…ZZZ` that
//! maps index 0 to `MKT`, so no ticker collides with the benchmark.

use crate::rng::{Draw, Stream};
use crate::tables::archetype::{self, ArchetypeRow};
use artha_core::ids::SymbolId;
use artha_core::market::{Archetype, Sector, SymbolInfo, Universe};

/// Largest universe the ticker scheme supports.
pub const MAX_UNIVERSE: u32 = 26 * 26 * 26;

/// Generator parameters of one symbol (not part of the contract).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SymbolParams {
    /// Market loading `β_i` (1 for the benchmark).
    pub beta: f64,
    /// Sector loading `γ_i` (0 for the benchmark).
    pub gamma: f64,
    /// Sector index 0–10.
    pub sector: usize,
    /// Initial price, dollars.
    pub price0: f64,
    /// Average daily volume, shares.
    pub adv: f64,
    /// Baseline daily idiosyncratic σ (annual ÷ √252).
    pub sigma: f64,
    /// Quoted spread, basis points.
    pub spread_bps: f64,
    /// Jump arrivals per session.
    pub jump_rate: f64,
    /// Probability of a minute without trades.
    pub no_trade_p: f64,
    /// Tick size, dollars.
    pub tick: f64,
    /// True for the benchmark.
    pub is_benchmark: bool,
}

/// Short sector label used in names and headlines.
pub fn sector_label(s: Sector) -> &'static str {
    match s {
        Sector::Technology => "Tech",
        Sector::HealthCare => "Health Care",
        Sector::Financials => "Financials",
        Sector::ConsumerDiscretionary => "Consumer Discretionary",
        Sector::ConsumerStaples => "Consumer Staples",
        Sector::Industrials => "Industrials",
        Sector::Energy => "Energy",
        Sector::Materials => "Materials",
        Sector::Utilities => "Utilities",
        Sector::RealEstate => "Real Estate",
        Sector::CommunicationServices => "Communication",
    }
}

/// Ticker of symbol `i`: `Z` + three letters; index 0 gives `ZMKT`.
pub fn ticker(i: u32) -> String {
    const MKT: u32 = 12 * 676 + 10 * 26 + 19;
    // 7919 is prime and coprime with 26³ = 2³·13³, so this is a bijection on 0..26³.
    let code = (MKT + (i % MAX_UNIVERSE) * 7_919) % MAX_UNIVERSE;
    let letters = [code / 676, (code / 26) % 26, code % 26];
    let mut s = String::with_capacity(4);
    s.push('Z');
    for l in letters {
        s.push(char::from(b'A' + l as u8));
    }
    s
}

/// Tick size for a price: 0.01 at or above $1.00, 0.0001 below.
pub fn tick_for(price: f64) -> f64 {
    if price >= 1.0 { 0.01 } else { 0.0001 }
}

/// Builds the universe and the per-symbol generator parameters for `n` symbols (benchmark included).
pub fn build(seed: u64, n: u32) -> (Universe, Vec<SymbolParams>) {
    let mut d = Draw::new(seed, Stream::Universe, 0, 0);
    let counts = archetype::counts(n);
    let mut kinds: Vec<&ArchetypeRow> = Vec::with_capacity(n as usize);
    for (row, c) in archetype::ROWS.iter().zip(counts) {
        kinds.extend(std::iter::repeat_n(row, c as usize));
    }
    // Fisher–Yates shuffle from the Universe stream.
    for i in (1..kinds.len()).rev() {
        let j = d.int_inclusive(0, i as u32) as usize;
        kinds.swap(i, j);
    }
    let mut symbols = Vec::with_capacity(n as usize);
    let mut params = Vec::with_capacity(n as usize);
    let b = archetype::BENCHMARK;
    symbols.push(SymbolInfo {
        id: SymbolId(0),
        ticker: ticker(0),
        name: "Synthetic Market Index".to_string(),
        sector: Sector::Financials,
        archetype: Archetype::IndexEtf,
        float_shares: b.float.0,
        shares_out: b.float.0,
        tick: tick_for(b.price.0),
        is_benchmark: true,
    });
    params.push(SymbolParams {
        beta: 1.0,
        gamma: 0.0,
        sector: 2,
        price0: b.price.0,
        adv: b.adv.0,
        sigma: 0.0,
        spread_bps: b.spread_bps,
        jump_rate: 0.0,
        no_trade_p: 0.0,
        tick: tick_for(b.price.0),
        is_benchmark: true,
    });
    let mut per_sector = [0u32; 11];
    for (k, row) in kinds.iter().enumerate() {
        let id = k as u32 + 1;
        let beta = (1.0 + 0.3 * d.normal()).clamp(0.3, 2.0);
        let gamma = d.uniform(0.3, 0.8);
        let sector = d.int_inclusive(0, 10) as usize;
        let price0 = d.log_uniform(row.price.0, row.price.1);
        let float = d.log_uniform(row.float.0, row.float.1);
        let adv = d.log_uniform(row.adv.0, row.adv.1);
        let vol = d.log_uniform(row.vol.0, row.vol.1);
        let shares_out = float * d.uniform(1.05, 1.6);
        per_sector[sector] += 1;
        let sec = Sector::ALL[sector];
        let tick = tick_for(price0);
        symbols.push(SymbolInfo {
            id: SymbolId(id),
            ticker: ticker(id),
            name: format!("Synthetic {} {}", sector_label(sec), per_sector[sector]),
            sector: sec,
            archetype: row.archetype,
            float_shares: float.round(),
            shares_out: shares_out.round(),
            tick,
            is_benchmark: false,
        });
        params.push(SymbolParams {
            beta,
            gamma,
            sector,
            price0,
            adv,
            sigma: vol / 252f64.sqrt(),
            spread_bps: row.spread_bps,
            jump_rate: row.jump_rate,
            no_trade_p: row.no_trade_p,
            tick,
            is_benchmark: false,
        });
    }
    (
        Universe {
            symbols,
            benchmark: SymbolId(0),
        },
        params,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn default_universe_matches_the_table() {
        let (u, p) = build(1, 200);
        assert_eq!(u.len(), 200);
        assert_eq!(u.symbols[0].ticker, "ZMKT");
        assert!(u.symbols[0].is_benchmark && p[0].beta == 1.0 && p[0].sigma == 0.0);
        let tickers: BTreeSet<_> = u.symbols.iter().map(|s| s.ticker.clone()).collect();
        assert_eq!(tickers.len(), 200);
        for (s, q) in u.symbols.iter().zip(&p) {
            assert_eq!(s.ticker.len(), 4);
            assert!(s.ticker.starts_with('Z'));
            assert_eq!(s.id.index(), u.symbols.iter().position(|x| x.id == s.id).unwrap());
            if !s.is_benchmark {
                let row = archetype::row(s.archetype);
                assert!(q.price0 >= row.price.0 && q.price0 <= row.price.1);
                assert!((0.3..=2.0).contains(&q.beta));
                assert!((0.3..0.8).contains(&q.gamma));
                assert!(s.name.starts_with("Synthetic "));
                assert_eq!(s.tick, tick_for(q.price0));
            }
        }
        let count = |a| u.symbols.iter().filter(|s| s.archetype == a).count();
        assert_eq!(count(Archetype::LargeCap), 60);
        assert_eq!(count(Archetype::NanoCap), 6);
        assert_eq!(count(Archetype::IndexEtf), 1);
        assert_eq!(build(1, 200).0, u);
        assert_ne!(build(2, 200).0, u);
    }

    #[test]
    fn tickers_are_unique_over_the_whole_range() {
        let all: BTreeSet<String> = (0..MAX_UNIVERSE).map(ticker).collect();
        assert_eq!(all.len(), MAX_UNIVERSE as usize);
    }
}
