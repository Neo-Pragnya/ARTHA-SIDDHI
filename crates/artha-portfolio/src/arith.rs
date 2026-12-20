//! Integer money helpers shared by sizing, the allocator and the view. Floors never round a
//! quantity or a limit up; per-share costs are rounded up.

use artha_core::money::{MICROS_PER_DOLLAR, Money, round_to_tick_micros};

/// Floating-point noise forgiven before a ceiling, in micro-dollars (a thousandth of one).
const CEIL_SLACK: f64 = 1e-3;

/// A price rounded to its tick, in micro-dollars; `None` if not finite or not positive.
pub fn px_micros(px: f64) -> Option<i64> {
    if !px.is_finite() || px <= 0.0 {
        return None;
    }
    round_to_tick_micros(px).filter(|m| *m > 0)
}

/// `floor(m × frac)`; zero for a non-positive amount or a non-finite or non-positive fraction.
pub fn frac_floor(m: Money, frac: f64) -> Money {
    if m.micros() <= 0 || !frac.is_finite() || frac <= 0.0 {
        return Money::ZERO;
    }
    let x = (m.micros() as f64 * frac).floor();
    if x >= i64::MAX as f64 {
        Money::MAX
    } else {
        Money::from_micros(x as i64)
    }
}

/// Dollars per share rounded up to whole micro-dollars; `None` if not finite or not positive.
pub fn ceil_micros(dollars: f64) -> Option<i64> {
    if !dollars.is_finite() || dollars <= 0.0 {
        return None;
    }
    let m = (dollars * MICROS_PER_DOLLAR as f64 - CEIL_SLACK).ceil().max(1.0);
    (m < i64::MAX as f64).then_some(m as i64)
}

/// `px_micros × (1 + buffer)`, the buffer part rounded up.
pub fn buffered(px_micros: i64, buffer: f64) -> i64 {
    if !buffer.is_finite() || buffer <= 0.0 {
        return px_micros;
    }
    let extra = (px_micros as f64 * buffer - CEIL_SLACK).ceil().max(0.0) as i64;
    px_micros.saturating_add(extra)
}

/// `floor(amount / per_share)` as a share count; zero when either is not positive.
pub fn shares(amount: Money, per_share_micros: i64) -> i64 {
    if amount.micros() <= 0 || per_share_micros <= 0 {
        0
    } else {
        amount.micros() / per_share_micros
    }
}

/// `qty × per_share` in micro-dollars, saturating.
pub fn times(qty: i64, per_share_micros: i64) -> Money {
    let n = i128::from(qty) * i128::from(per_share_micros);
    Money::from_micros(n.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64)
}

/// `floor(m × num / den)` exactly, in integers; zero when `den = 0` or `m ≤ 0`.
pub fn ratio_floor(m: Money, num: u32, den: u32) -> Money {
    if den == 0 || m.micros() <= 0 {
        return Money::ZERO;
    }
    let x = i128::from(m.micros()) * i128::from(num) / i128::from(den);
    Money::from_micros(x.min(i128::from(i64::MAX)) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_round_the_safe_way() {
        assert_eq!(ceil_micros(0.42), Some(420_000));
        assert_eq!(ceil_micros(0.420_000_4), Some(420_001));
        assert_eq!(ceil_micros(0.0), None);
        assert_eq!(buffered(10_000_000, 0.005), 10_050_000);
        assert_eq!(buffered(10_010_000, 0.005), 10_060_050);
        assert_eq!(
            frac_floor(Money::from_dollars(100_000.0), 0.1),
            Money::from_dollars(10_000.0)
        );
        assert_eq!(frac_floor(Money::from_micros(-5), 0.5), Money::ZERO);
        assert_eq!(shares(Money::from_micros(999), 100), 9);
        assert_eq!(
            ratio_floor(Money::from_dollars(110.0), 25, 110),
            Money::from_dollars(25.0)
        );
        assert_eq!(ratio_floor(Money::from_micros(100), 1, 3), Money::from_micros(33));
        assert_eq!(px_micros(10.004), Some(10_000_000));
        assert_eq!(px_micros(-1.0), None);
    }
}
