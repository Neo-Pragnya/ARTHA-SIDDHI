//! Market data: symbols, the universe, bars, quotes, halts and catalyst items (docs/03 §3).

use crate::ids::SymbolId;
use crate::time::{Session, Ts};
use serde::{Deserialize, Serialize};
use std::fmt;

/// One of the 11 GICS-style sectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Sector {
    /// Information technology.
    Technology,
    /// Health care.
    HealthCare,
    /// Financials.
    Financials,
    /// Consumer discretionary.
    ConsumerDiscretionary,
    /// Consumer staples.
    ConsumerStaples,
    /// Industrials.
    Industrials,
    /// Energy.
    Energy,
    /// Materials.
    Materials,
    /// Utilities.
    Utilities,
    /// Real estate.
    RealEstate,
    /// Communication services.
    CommunicationServices,
}

impl Sector {
    /// All sectors in declaration order.
    pub const ALL: [Sector; 11] = [
        Sector::Technology,
        Sector::HealthCare,
        Sector::Financials,
        Sector::ConsumerDiscretionary,
        Sector::ConsumerStaples,
        Sector::Industrials,
        Sector::Energy,
        Sector::Materials,
        Sector::Utilities,
        Sector::RealEstate,
        Sector::CommunicationServices,
    ];
}

/// Size class of a symbol, which drives its synthetic behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Archetype {
    /// Nano capitalisation.
    NanoCap,
    /// Micro capitalisation.
    MicroCap,
    /// Small capitalisation.
    SmallCap,
    /// Mid capitalisation.
    MidCap,
    /// Large capitalisation.
    LargeCap,
    /// An index fund (the benchmark).
    IndexEtf,
}

/// Static description of a symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SymbolInfo {
    /// Index in the universe.
    pub id: SymbolId,
    /// Ticker; synthetic tickers are 4 letters starting with "Z", plus the benchmark "ZMKT".
    pub ticker: String,
    /// Display name.
    pub name: String,
    /// Sector.
    pub sector: Sector,
    /// Size archetype.
    pub archetype: Archetype,
    /// Free-float shares.
    pub float_shares: f64,
    /// Shares outstanding.
    pub shares_out: f64,
    /// Tick size in dollars (0.01 at or above $1.00, 0.0001 below).
    pub tick: f64,
    /// True for the benchmark.
    pub is_benchmark: bool,
}

/// The symbols of a run; `symbols[i].id == SymbolId(i)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Universe {
    /// Symbols indexed by `SymbolId`.
    pub symbols: Vec<SymbolInfo>,
    /// The benchmark symbol.
    pub benchmark: SymbolId,
}

impl Universe {
    /// The symbol with this id.
    pub fn get(&self, id: SymbolId) -> Option<&SymbolInfo> {
        self.symbols.get(id.index())
    }

    /// The symbol with this ticker (case-sensitive; tickers are upper case).
    pub fn by_ticker(&self, ticker: &str) -> Option<&SymbolInfo> {
        self.symbols.iter().find(|s| s.ticker == ticker)
    }

    /// Number of symbols including the benchmark.
    pub fn len(&self) -> usize {
        self.symbols.len()
    }

    /// True when there are no symbols.
    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }
}

/// An OHLCV bar; `ts` is the bar's open time.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Bar {
    /// Bar open time.
    pub ts: Ts,
    /// Open price.
    pub o: f64,
    /// High price.
    pub h: f64,
    /// Low price.
    pub l: f64,
    /// Close price.
    pub c: f64,
    /// Volume in shares.
    pub v: f64,
    /// Volume-weighted price of the bar.
    pub vwap: f64,
    /// Trade count (0 = no trades; then o=h=l=c=previous close and v=0).
    pub n: u32,
    /// Session the bar belongs to.
    pub session: Session,
}

/// Why a bar failed validation; `code()` is the `DataFault` code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BarFault {
    /// A price, volume or VWAP is NaN or infinite.
    NonFinite,
    /// A price is zero or negative.
    NonPositivePrice,
    /// `l > min(o, c)` or `max(o, c) > h`.
    RangeInverted,
    /// Volume is negative.
    NegativeVolume,
    /// VWAP lies outside `[l, h]`.
    VwapOutsideRange,
    /// `n = 0` but the bar is not flat with zero volume.
    EmptyBarNotFlat,
}

impl BarFault {
    /// Stable snake_case code for `DataFault` events.
    pub fn code(self) -> &'static str {
        match self {
            Self::NonFinite => "bar_non_finite",
            Self::NonPositivePrice => "bar_non_positive_price",
            Self::RangeInverted => "bar_range_inverted",
            Self::NegativeVolume => "bar_negative_volume",
            Self::VwapOutsideRange => "bar_vwap_outside_range",
            Self::EmptyBarNotFlat => "bar_empty_not_flat",
        }
    }
}

impl fmt::Display for BarFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl Bar {
    /// Checks the bar invariants of docs/03 §3: finite, prices > 0, `l ≤ min(o,c) ≤ max(o,c) ≤ h`,
    /// `v ≥ 0`, `l ≤ vwap ≤ h`, and a flat zero-volume bar when `n = 0`.
    pub fn validate(&self) -> Result<(), BarFault> {
        let vals = [self.o, self.h, self.l, self.c, self.v, self.vwap];
        if !vals.iter().all(|x| x.is_finite()) {
            return Err(BarFault::NonFinite);
        }
        if self.o <= 0.0 || self.h <= 0.0 || self.l <= 0.0 || self.c <= 0.0 {
            return Err(BarFault::NonPositivePrice);
        }
        if self.l > self.o.min(self.c) || self.o.max(self.c) > self.h {
            return Err(BarFault::RangeInverted);
        }
        if self.v < 0.0 {
            return Err(BarFault::NegativeVolume);
        }
        if self.vwap < self.l || self.vwap > self.h {
            return Err(BarFault::VwapOutsideRange);
        }
        // Ranges are ordered at this point, so the bar is flat exactly when `h` is not above `l`.
        if self.n == 0 && (self.v > 0.0 || self.h > self.l) {
            return Err(BarFault::EmptyBarNotFlat);
        }
        Ok(())
    }

    /// True when the bar passes [`Bar::validate`].
    pub fn is_valid(&self) -> bool {
        self.validate().is_ok()
    }
}

/// Top of book.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Quote {
    /// Quote time.
    pub ts: Ts,
    /// Best bid, dollars.
    pub bid: f64,
    /// Best ask, dollars.
    pub ask: f64,
    /// Bid size, shares.
    pub bid_sz: f64,
    /// Ask size, shares.
    pub ask_sz: f64,
}

impl Quote {
    /// Midpoint price, dollars.
    pub fn mid(&self) -> f64 {
        f64::midpoint(self.bid, self.ask)
    }

    /// Spread in basis points of the mid: `(ask − bid) / mid × 1e4`; `None` if the mid is not positive.
    pub fn spread_bps(&self) -> Option<f64> {
        let mid = self.mid();
        (mid > 0.0 && mid.is_finite()).then(|| (self.ask - self.bid) / mid * 1e4)
    }
}

/// Reason for a trading halt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum HaltCode {
    /// Limit-up/limit-down volatility pause.
    Volatility,
    /// News pending.
    NewsPending,
}

/// A trading halt; `end = None` while it lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Halt {
    /// Halted symbol.
    pub symbol: SymbolId,
    /// Halt start.
    pub start: Ts,
    /// Resumption time, once known.
    pub end: Option<Ts>,
    /// Reason.
    pub code: HaltCode,
}

/// Kind of a catalyst item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum CatalystKind {
    /// Earnings release.
    Earnings,
    /// Guidance change.
    Guidance,
    /// Regulatory decision.
    Regulatory,
    /// Contract award.
    Contract,
    /// Share offering.
    Offering,
    /// Paid promotion.
    Promotion,
    /// Analyst action.
    Analyst,
    /// Anything else.
    Other,
}

/// A news or event item about a symbol. The headline is untrusted text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CatalystItem {
    /// Item id.
    pub id: u64,
    /// Symbol concerned.
    pub symbol: SymbolId,
    /// Publication time.
    pub ts: Ts,
    /// Kind.
    pub kind: CatalystKind,
    /// Headline (render as text, never HTML).
    pub headline: String,
    /// Source credibility, 0..1.
    pub credibility: f64,
    /// Sentiment, -1..1.
    pub sentiment: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples;

    #[test]
    fn valid_bar_passes() {
        assert_eq!(samples::bar().validate(), Ok(()));
    }

    #[test]
    fn bar_faults() {
        let ok = samples::bar();
        let cases = [
            (Bar { h: f64::NAN, ..ok }, BarFault::NonFinite),
            (Bar { l: 0.0, ..ok }, BarFault::NonPositivePrice),
            (Bar { l: 10.6, ..ok }, BarFault::RangeInverted),
            (Bar { h: 10.1, ..ok }, BarFault::RangeInverted),
            (Bar { v: -1.0, ..ok }, BarFault::NegativeVolume),
            (Bar { vwap: 12.0, ..ok }, BarFault::VwapOutsideRange),
            (Bar { n: 0, ..ok }, BarFault::EmptyBarNotFlat),
        ];
        for (bar, fault) in cases {
            assert_eq!(bar.validate(), Err(fault), "{bar:?}");
        }
        let flat = Bar {
            o: 10.0,
            h: 10.0,
            l: 10.0,
            c: 10.0,
            v: 0.0,
            vwap: 10.0,
            n: 0,
            ..ok
        };
        assert!(flat.is_valid());
    }

    #[test]
    fn quote_spread() {
        let q = samples::quote();
        assert!((q.spread_bps().unwrap() - 0.02 / 10.5 * 1e4).abs() < 1e-9);
        let bad = Quote {
            bid: 0.0,
            ask: 0.0,
            ..q
        };
        assert_eq!(bad.spread_bps(), None);
    }
}
