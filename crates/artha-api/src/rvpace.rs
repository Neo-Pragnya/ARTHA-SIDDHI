//! The `rv_pace` indicator series (docs/04 §4): per regular-session minute, today's realised variance of
//! one-minute log returns so far over the forecast variance for the same part of the session. It repeats
//! the feature `IntradayFeatures::rv_pace` (docs/06 §4) over a bar history, from the day's volatility
//! context the driver recorded at each open ([`DayVol`]).

use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::market::Bar;
use artha_core::time::{MINUTE_MS, Session, Timeframe, TradingDay, Ts};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The volatility context of one session, as the kernel set it at the open.
#[derive(Debug, Clone, PartialEq)]
pub struct DayVol {
    /// Forecast standard deviation of the day's open-to-close log return, by symbol index (a fraction).
    pub sigma: Vec<Option<f64>>,
    /// Cumulative seasonal variance share `U_m` by minute of session (`U_0 = 0`), shared by all symbols.
    pub cum_share: Arc<[f64]>,
}

/// `rv_pace` after each one-minute bar of `bars` (oldest first), aligned to `bars`.
///
/// For a regular-session bar at minute `m` of day `d` (`m = (ts − open) / 1 min`), with `r` the log
/// return from the previous regular close of `d` (the session's first open for the first bar),
/// the value is `Σ r² / (σ_d² · U_m)`; `None` outside the regular session, without a context for `d`
/// or a symbol forecast, and where `U_m = 0` (the first minute). The sum restarts each session.
pub fn rv_pace_1m(bars: &[Bar], symbol: usize, vol: &BTreeMap<TradingDay, DayVol>) -> Vec<Option<f64>> {
    let cal = UsEquityCalendar;
    let mut day: Option<TradingDay> = None;
    let mut open = Ts(0);
    let mut prev_lc = 0.0;
    let mut rv_sum = 0.0;
    bars.iter()
        .map(|b| {
            if b.session != Session::Regular {
                return None;
            }
            let today = cal.trading_day_of(b.ts);
            if day != Some(today) {
                day = Some(today);
                open = cal.session_bounds(today).open;
                prev_lc = b.o.ln();
                rv_sum = 0.0;
            }
            let lc = b.c.ln();
            let ret = lc - prev_lc;
            rv_sum += ret * ret;
            prev_lc = lc;
            let minute = usize::try_from(b.ts.ms_since(open).max(0) / MINUTE_MS).ok()?;
            let ctx = vol.get(&today)?;
            let s = (*ctx.sigma.get(symbol)?)?;
            let u = *ctx.cum_share.get(minute)?;
            let s2 = s * s;
            (u > 0.0 && s2 > 0.0).then(|| rv_sum / (s2 * u))
        })
        .collect()
}

/// `rv_pace` aligned to `bars` of `tf`: for `1m` the value after each bar; for `5m` and `15m` the value
/// after the bar's last one-minute bar (`minute` holds the one-minute bars and their values); `None`
/// for `1d`.
pub fn align(bars: &[Bar], tf: Timeframe, minute: &[Bar], values: &[Option<f64>]) -> Vec<Option<f64>> {
    let Some(len) = tf.minutes() else {
        return vec![None; bars.len()];
    };
    bars.iter()
        .map(|b| {
            let end = b.ts.plus_ms(i64::from(len) * MINUTE_MS);
            let i = minute.partition_point(|x| x.ts < end);
            if i == 0 || minute[i - 1].ts < b.ts {
                return None;
            }
            values.get(i - 1).copied().flatten()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use artha_core::calendar::et_instant;

    fn bar(ts: Ts, o: f64, c: f64) -> Bar {
        Bar {
            ts,
            o,
            h: o.max(c),
            l: o.min(c),
            c,
            v: 100.0,
            vwap: c,
            n: 1,
            session: Session::Regular,
        }
    }

    #[test]
    fn matches_the_feature_definition() {
        let d = TradingDay::from_ymd(2025, 1, 2).unwrap();
        let open = et_instant(d, 9, 30);
        let closes = [100.0, 101.0, 100.5, 102.0];
        let bars: Vec<Bar> = closes
            .iter()
            .enumerate()
            .map(|(i, c)| {
                bar(
                    open.plus_ms(i as i64 * MINUTE_MS),
                    if i == 0 { 99.0 } else { closes[i - 1] },
                    *c,
                )
            })
            .collect();
        let cum: Arc<[f64]> = (0..=390).map(|m| f64::from(m) / 390.0).collect::<Vec<_>>().into();
        let mut vol = BTreeMap::new();
        vol.insert(
            d,
            DayVol {
                sigma: vec![Some(0.02)],
                cum_share: cum.clone(),
            },
        );
        let got = rv_pace_1m(&bars, 0, &vol);
        assert_eq!(got[0], None, "U_0 = 0");
        let mut sum = (100.0f64 / 99.0).ln().powi(2);
        for m in 1..4 {
            sum += (closes[m] / closes[m - 1]).ln().powi(2);
            let want = sum / (0.0004 * cum[m]);
            assert!(
                (got[m].unwrap() - want).abs() < 1e-9 * want,
                "minute {m}: {:?} vs {want}",
                got[m]
            );
        }
        // Without a context for the day, or for the symbol, there is no value.
        assert!(rv_pace_1m(&bars, 1, &vol).iter().all(Option::is_none));
        assert!(rv_pace_1m(&bars, 0, &BTreeMap::new()).iter().all(Option::is_none));
        // A 5-minute bar takes the value after its last minute.
        let b5 = [bar(open, 99.0, 102.0)];
        assert_eq!(align(&b5, Timeframe::M5, &bars, &got), vec![got[3]]);
        assert_eq!(align(&b5, Timeframe::D1, &bars, &got), vec![None]);
    }
}
