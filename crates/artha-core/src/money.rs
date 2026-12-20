//! `Money`: integer micro-dollars, plus the tick rule for prices (docs/03 §2–3).

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

/// Micro-dollars in one dollar.
pub const MICROS_PER_DOLLAR: i64 = 1_000_000;

/// Tick size in dollars for a price: 0.01 at or above $1.00, 0.0001 below.
pub fn tick_size(px: f64) -> f64 {
    if px >= 1.0 { 0.01 } else { 0.0001 }
}

/// Tick size in micro-dollars for a price (10 000 at or above $1.00, 100 below).
pub fn tick_micros(px: f64) -> i64 {
    if px >= 1.0 { 10_000 } else { 100 }
}

/// Price rounded to its tick, half away from zero, in micro-dollars; `None` if `px` is not finite.
pub fn round_to_tick_micros(px: f64) -> Option<i64> {
    if !px.is_finite() {
        return None;
    }
    let tick = tick_micros(px);
    let ticks = (px * (MICROS_PER_DOLLAR / tick) as f64).round();
    Some(ticks as i64 * tick)
}

/// Price rounded to its tick (dollars), half away from zero. Non-finite input is returned unchanged.
pub fn round_to_tick(px: f64) -> f64 {
    round_to_tick_micros(px).map_or(px, |m| m as f64 / MICROS_PER_DOLLAR as f64)
}

/// An amount of US dollars as an integer count of micro-dollars (1e-6 USD).
///
/// Wire form: a JSON number in dollars with at most six decimals. The `+`, `-` and unary `-`
/// operators saturate at the `i64` bounds; use the `checked_*` methods where overflow must be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "openapi", schema(value_type = f64, example = 1234.56))]
pub struct Money(pub i64);

impl Money {
    /// Zero dollars.
    pub const ZERO: Money = Money(0);
    /// Largest representable amount.
    pub const MAX: Money = Money(i64::MAX);
    /// Smallest representable amount.
    pub const MIN: Money = Money(i64::MIN);

    /// Builds from micro-dollars.
    pub const fn from_micros(m: i64) -> Self {
        Self(m)
    }

    /// The amount in micro-dollars.
    pub const fn micros(self) -> i64 {
        self.0
    }

    /// Converts dollars to micro-dollars, rounding half away from zero.
    ///
    /// `NaN` maps to zero and infinities saturate; use [`Money::try_from_dollars`] to reject them.
    pub fn from_dollars(x: f64) -> Self {
        Self((x * MICROS_PER_DOLLAR as f64).round() as i64)
    }

    /// Like [`Money::from_dollars`] but `None` for non-finite or out-of-range input.
    pub fn try_from_dollars(x: f64) -> Option<Self> {
        let m = (x * MICROS_PER_DOLLAR as f64).round();
        (m.is_finite() && m >= i64::MIN as f64 && m < i64::MAX as f64).then_some(Self(m as i64))
    }

    /// The amount in dollars (exact for amounts below about 9 billion dollars).
    pub fn dollars(self) -> f64 {
        self.0 as f64 / MICROS_PER_DOLLAR as f64
    }

    /// Notional of `qty` shares at `px` dollars, the price taken as given (rounded only to the micro-dollar,
    /// never to the tick: a fill states its price exactly). Saturates at the bounds.
    ///
    /// A non-finite `px` yields zero.
    pub fn notional(px: f64, qty: i64) -> Self {
        let Some(px_micros) = Money::try_from_dollars(px) else {
            return Self::ZERO;
        };
        let n = i128::from(px_micros.0) * i128::from(qty);
        Self(n.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64)
    }

    /// Checked addition.
    pub fn checked_add(self, rhs: Money) -> Option<Money> {
        self.0.checked_add(rhs.0).map(Money)
    }

    /// Checked subtraction.
    pub fn checked_sub(self, rhs: Money) -> Option<Money> {
        self.0.checked_sub(rhs.0).map(Money)
    }

    /// Checked negation.
    pub fn checked_neg(self) -> Option<Money> {
        self.0.checked_neg().map(Money)
    }

    /// Checked multiplication by an integer (e.g. a share count).
    pub fn checked_mul(self, k: i64) -> Option<Money> {
        self.0.checked_mul(k).map(Money)
    }

    /// Multiplies by a ratio and rounds half away from zero (e.g. a fee rate); saturates.
    #[must_use]
    pub fn scale(self, k: f64) -> Money {
        Money((self.0 as f64 * k).round() as i64)
    }

    /// Absolute value (saturating).
    #[must_use]
    pub fn abs(self) -> Money {
        Money(self.0.saturating_abs())
    }

    /// True when below zero.
    pub fn is_negative(self) -> bool {
        self.0 < 0
    }

    /// True when exactly zero.
    pub fn is_zero(self) -> bool {
        self.0 == 0
    }
}

impl Add for Money {
    type Output = Money;
    fn add(self, rhs: Money) -> Money {
        Money(self.0.saturating_add(rhs.0))
    }
}

impl Sub for Money {
    type Output = Money;
    fn sub(self, rhs: Money) -> Money {
        Money(self.0.saturating_sub(rhs.0))
    }
}

impl Neg for Money {
    type Output = Money;
    fn neg(self) -> Money {
        Money(self.0.saturating_neg())
    }
}

impl AddAssign for Money {
    fn add_assign(&mut self, rhs: Money) {
        *self = *self + rhs;
    }
}

impl SubAssign for Money {
    fn sub_assign(&mut self, rhs: Money) {
        *self = *self - rhs;
    }
}

impl Sum for Money {
    fn sum<I: Iterator<Item = Money>>(iter: I) -> Money {
        iter.fold(Money::ZERO, Add::add)
    }
}

impl<'a> Sum<&'a Money> for Money {
    fn sum<I: Iterator<Item = &'a Money>>(iter: I) -> Money {
        iter.copied().sum()
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        let per = MICROS_PER_DOLLAR.unsigned_abs();
        let cents = (abs % per + 5_000) / 10_000;
        let (whole, cents) = if cents == 100 {
            (abs / per + 1, 0)
        } else {
            (abs / per, cents)
        };
        write!(f, "{sign}${whole}.{cents:02}")
    }
}

impl Serialize for Money {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_f64(self.dollars())
    }
}

impl<'de> Deserialize<'de> for Money {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let x = f64::deserialize(d)?;
        Money::try_from_dollars(x)
            .ok_or_else(|| serde::de::Error::custom(format!("invalid money amount {x}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn from_dollars_rounds_half_away_from_zero() {
        assert_eq!(Money::from_dollars(1.0), Money(1_000_000));
        assert_eq!(Money::from_dollars(0.000_000_5), Money(1));
        assert_eq!(Money::from_dollars(-0.000_000_5), Money(-1));
        assert_eq!(Money::from_dollars(0.000_000_4), Money(0));
        assert_eq!(Money::from_dollars(f64::NAN), Money::ZERO);
        assert_eq!(Money::try_from_dollars(f64::INFINITY), None);
    }

    #[test]
    fn notional_takes_the_price_as_given() {
        assert_eq!(Money::notional(10.004, 100), Money::from_dollars(1000.4));
        assert_eq!(Money::notional(46.99, 212), Money::from_dollars(9_961.88));
        assert_eq!(Money::notional(0.123_456, 1000), Money::from_dollars(123.456));
        assert_eq!(Money::notional(f64::NAN, 10), Money::ZERO);
        assert_eq!(Money::notional(1e12, i64::MAX), Money::MAX);
        assert_eq!(round_to_tick(12.345_6), 12.35);
        assert_eq!(tick_size(0.99), 0.0001);
    }

    #[test]
    fn serde_is_dollars() {
        let m = Money::from_dollars(1_234.567_891);
        assert_eq!(serde_json::to_string(&m).unwrap(), "1234.567891");
        assert_eq!(serde_json::from_str::<Money>("1234.567891").unwrap(), m);
        assert_eq!(
            serde_json::from_str::<Money>("100000").unwrap(),
            Money::from_dollars(100_000.0)
        );
        assert_eq!(serde_json::to_string(&Money::ZERO).unwrap(), "0.0");
    }

    #[test]
    fn display_rounds_to_cents() {
        assert_eq!(Money::from_dollars(12.345).to_string(), "$12.35");
        assert_eq!(Money::from_dollars(-0.999).to_string(), "-$1.00");
        assert_eq!(Money::ZERO.to_string(), "$0.00");
    }

    #[test]
    fn checked_ops_see_overflow() {
        assert_eq!(Money::MAX.checked_add(Money(1)), None);
        assert_eq!(Money::MIN.checked_neg(), None);
        assert_eq!(Money::MAX + Money(1), Money::MAX);
        assert_eq!(Money(5).checked_mul(3), Some(Money(15)));
        assert_eq!(Money::from_dollars(100.0).scale(0.001), Money::from_dollars(0.1));
    }

    proptest! {
        #[test]
        fn add_sub_inverse(a in -1_000_000_000_000_i64..1_000_000_000_000, b in -1_000_000_000_000_i64..1_000_000_000_000) {
            let (a, b) = (Money(a), Money(b));
            prop_assert_eq!(a + b - b, a);
            prop_assert_eq!(a.checked_add(b), Some(a + b));
            prop_assert_eq!(-(-a), a);
        }

        #[test]
        fn sum_is_order_independent(xs in proptest::collection::vec(-1_000_000_000_i64..1_000_000_000, 0..50)) {
            let fwd: Money = xs.iter().map(|&x| Money(x)).sum();
            let rev: Money = xs.iter().rev().map(|&x| Money(x)).sum();
            prop_assert_eq!(fwd, rev);
            prop_assert_eq!(fwd.micros(), xs.iter().sum::<i64>());
        }

        #[test]
        fn dollars_round_trip(m in -9_000_000_000_000_000_i64..9_000_000_000_000_000) {
            // Exact below 2^53 micro-dollars (about 9 billion dollars).
            let m = Money(m / 1000);
            prop_assert_eq!(Money::from_dollars(m.dollars()), m);
            let json = serde_json::to_string(&m).unwrap();
            prop_assert_eq!(serde_json::from_str::<Money>(&json).unwrap(), m);
        }

        #[test]
        fn notional_is_linear_in_qty(px in 0.0001_f64..5000.0, q in 1_i64..100_000) {
            let one = Money::notional(px, 1);
            prop_assert_eq!(Money::notional(px, q), Money(one.micros() * q));
            prop_assert_eq!(one, Money::from_dollars(px));
            let on_tick = round_to_tick(px);
            prop_assert_eq!(Money::notional(on_tick, 1).micros() % tick_micros(on_tick), 0);
        }

        #[test]
        fn from_dollars_within_half_micro(x in -1.0e6_f64..1.0e6) {
            let m = Money::from_dollars(x);
            prop_assert!((m.dollars() - x).abs() <= 0.5e-6 + 1e-9);
        }
    }
}
