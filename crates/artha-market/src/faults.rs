//! Data faults at the provider boundary (the `data_faults` script, docs/05 §9), from the `Faults`
//! stream keyed by `(day, minute index)`.
//!
//! Each bar of a minute batch is, with probability `rate`, dropped, duplicated, swapped with the
//! next bar (breaking the `SymbolId` order) or replaced by an invalid bar (`h` below `l`), with equal
//! odds. Truth and warm-up data are not affected.

use crate::rng::{Draw, Stream};
use artha_core::ids::SymbolId;
use artha_core::market::Bar;

/// Applies faults to one minute's bars in place.
pub fn apply(seed: u64, day_key: u64, minute: usize, rate: f64, bars: &mut Vec<(SymbolId, Bar)>) {
    if rate <= 0.0 || bars.is_empty() {
        return;
    }
    let mut d = Draw::new(seed, Stream::Faults, day_key, minute as u64);
    let mut out = Vec::with_capacity(bars.len() + 4);
    let mut i = 0;
    while i < bars.len() {
        let (id, bar) = bars[i];
        if d.unit() >= rate {
            out.push((id, bar));
            i += 1;
            continue;
        }
        match d.int_inclusive(0, 3) {
            0 => {}
            1 => {
                out.push((id, bar));
                out.push((id, bar));
            }
            2 if i + 1 < bars.len() => {
                out.push(bars[i + 1]);
                out.push((id, bar));
                i += 1;
            }
            _ => out.push((
                id,
                Bar {
                    h: bar.l * 0.99,
                    ..bar
                },
            )),
        }
        i += 1;
    }
    *bars = out;
}

#[cfg(test)]
mod tests {
    use super::*;
    use artha_core::time::{Session, Ts};

    fn bar() -> Bar {
        Bar {
            ts: Ts(0),
            o: 10.0,
            h: 10.5,
            l: 9.9,
            c: 10.2,
            v: 1000.0,
            vwap: 10.1,
            n: 5,
            session: Session::Regular,
        }
    }

    #[test]
    fn faults_appear_at_about_the_rate() {
        let base: Vec<(SymbolId, Bar)> = (0..200).map(|i| (SymbolId(i), bar())).collect();
        let mut changed = 0;
        let mut invalid = 0;
        for minute in 0..100 {
            let mut b = base.clone();
            apply(3, 9, minute, 0.05, &mut b);
            invalid += b.iter().filter(|(_, x)| !x.is_valid()).count();
            if b != base {
                changed += 1;
            }
        }
        assert!(changed > 90, "{changed}");
        // 200 bars × 100 minutes × 5% × ¼ invalid ≈ 250.
        assert!((150..350).contains(&invalid), "{invalid}");
        let mut same = base.clone();
        apply(3, 9, 0, 0.0, &mut same);
        assert_eq!(same, base);
    }
}
