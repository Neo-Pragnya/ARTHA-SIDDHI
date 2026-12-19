//! Trading calendar and clock: the `Calendar` and `Clock` traits and `UsEquityCalendar` (docs/03 §2, docs/02 §7).

use crate::config::BucketWindow;
use crate::time::{BucketId, MINUTE_MS, Session, TradingDay, Ts};
use chrono::{Datelike, NaiveDate, NaiveTime, TimeZone};
use chrono_tz::America::New_York;
use serde::{Deserialize, Serialize};

/// The four boundaries of a trading day as instants (early closes included).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SessionBounds {
    /// Start of pre-market (07:00 ET).
    pub pre_open: Ts,
    /// Regular open (09:30 ET).
    pub open: Ts,
    /// Regular close (16:00 ET, or 13:00 ET on an early close).
    pub close: Ts,
    /// End of post-market (20:00 ET).
    pub post_close: Ts,
    /// True on a 13:00 ET early close.
    pub early_close: bool,
}

impl SessionBounds {
    /// Length of the regular session in minutes (390, or 210 on an early close).
    pub fn regular_minutes(&self) -> u16 {
        (self.close.ms_since(self.open) / MINUTE_MS) as u16
    }
}

/// A trading calendar in the America/New_York time zone.
pub trait Calendar: Send + Sync {
    /// True when the exchange holds a regular session on `d`.
    fn is_trading_day(&self, d: TradingDay) -> bool;
    /// The first trading day strictly after `d`.
    fn next_trading_day(&self, d: TradingDay) -> TradingDay;
    /// The last trading day strictly before `d`.
    fn prev_trading_day(&self, d: TradingDay) -> TradingDay;
    /// Pre-open, open, close and post-close of `d` (computed for any date; check `is_trading_day` first).
    fn session_bounds(&self, d: TradingDay) -> SessionBounds;
    /// The America/New_York calendar date of `ts`.
    fn trading_day_of(&self, ts: Ts) -> TradingDay;
    /// The session `ts` falls in; `Closed` on non-trading days.
    fn session_at(&self, ts: Ts) -> Session;
    /// Minutes since the regular open (0 at the open); `None` outside the regular session.
    fn minute_of_session(&self, ts: Ts) -> Option<u16>;
    /// The bucket whose window contains `ts` on a trading day, if any (enabled or not).
    ///
    /// First match in `buckets` order, except that on an early close PowerHour (the last hour) wins.
    fn bucket_at(&self, ts: Ts, buckets: &[BucketWindow]) -> Option<BucketId>;
}

/// A source of the current time: virtual in backtests and paper runs, real only in the shell.
pub trait Clock: Send + Sync {
    /// The current instant.
    fn now(&self) -> Ts;
}

/// A clock that always returns the same instant (tests, replays).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedClock(pub Ts);

impl Clock for FixedClock {
    fn now(&self) -> Ts {
        self.0
    }
}

/// NYSE full-day closures, 2024–2027 (including the 9 January 2025 national day of mourning).
#[rustfmt::skip]
pub const HOLIDAYS: &[(i32, u32, u32)] = &[
    (2024, 1, 1), (2024, 1, 15), (2024, 2, 19), (2024, 3, 29), (2024, 5, 27), (2024, 6, 19),
    (2024, 7, 4), (2024, 9, 2), (2024, 11, 28), (2024, 12, 25),
    (2025, 1, 1), (2025, 1, 9), (2025, 1, 20), (2025, 2, 17), (2025, 4, 18), (2025, 5, 26),
    (2025, 6, 19), (2025, 7, 4), (2025, 9, 1), (2025, 11, 27), (2025, 12, 25),
    (2026, 1, 1), (2026, 1, 19), (2026, 2, 16), (2026, 4, 3), (2026, 5, 25), (2026, 6, 19),
    (2026, 7, 3), (2026, 9, 7), (2026, 11, 26), (2026, 12, 25),
    (2027, 1, 1), (2027, 1, 18), (2027, 2, 15), (2027, 3, 26), (2027, 5, 31), (2027, 6, 18),
    (2027, 7, 5), (2027, 9, 6), (2027, 11, 25), (2027, 12, 24),
];

/// NYSE 13:00 ET early closes, 2024–2027.
#[rustfmt::skip]
pub const EARLY_CLOSES: &[(i32, u32, u32)] = &[
    (2024, 7, 3), (2024, 11, 29), (2024, 12, 24),
    (2025, 7, 3), (2025, 11, 28), (2025, 12, 24),
    (2026, 11, 27), (2026, 12, 24),
    (2027, 11, 26),
];

/// First year covered by the built-in table.
pub const TABLE_FIRST_YEAR: i32 = 2024;
/// Last year covered by the built-in table.
pub const TABLE_LAST_YEAR: i32 = 2027;

/// US equity calendar with the built-in holiday and early-close table for 2024–2027.
///
/// Outside 2024–2027 every weekday is treated as a full trading day.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UsEquityCalendar;

fn in_table(table: &[(i32, u32, u32)], d: NaiveDate) -> bool {
    table.contains(&(d.year(), d.month(), d.day()))
}

/// The instant of a wall-clock time in America/New_York on `d` (07:00–20:00 never hit a DST gap).
pub fn et_instant(d: TradingDay, hour: u32, minute: u32) -> Ts {
    let local =
        d.0.and_time(NaiveTime::from_hms_opt(hour, minute, 0).unwrap_or(NaiveTime::MIN));
    match New_York.from_local_datetime(&local).earliest() {
        Some(dt) => Ts(dt.timestamp_millis()),
        // Unreachable for the hours this crate uses; fall back to standard time (UTC−5).
        None => Ts(local.and_utc().timestamp_millis() + 5 * 3_600_000),
    }
}

impl UsEquityCalendar {
    /// True when `d` is a 13:00 ET early close.
    pub fn is_early_close(&self, d: TradingDay) -> bool {
        in_table(EARLY_CLOSES, d.0)
    }

    /// True when `d` is a listed full-day holiday.
    pub fn is_holiday(&self, d: TradingDay) -> bool {
        in_table(HOLIDAYS, d.0)
    }
}

impl Calendar for UsEquityCalendar {
    fn is_trading_day(&self, d: TradingDay) -> bool {
        !d.is_weekend() && !self.is_holiday(d)
    }

    fn next_trading_day(&self, d: TradingDay) -> TradingDay {
        let mut x = d.succ();
        while !self.is_trading_day(x) {
            x = x.succ();
        }
        x
    }

    fn prev_trading_day(&self, d: TradingDay) -> TradingDay {
        let mut x = d.pred();
        while !self.is_trading_day(x) {
            x = x.pred();
        }
        x
    }

    fn session_bounds(&self, d: TradingDay) -> SessionBounds {
        let early_close = self.is_early_close(d);
        let close_hour = if early_close { 13 } else { 16 };
        SessionBounds {
            pre_open: et_instant(d, 7, 0),
            open: et_instant(d, 9, 30),
            close: et_instant(d, close_hour, 0),
            post_close: et_instant(d, 20, 0),
            early_close,
        }
    }

    fn trading_day_of(&self, ts: Ts) -> TradingDay {
        let utc = ts.to_utc().unwrap_or_default();
        TradingDay(utc.with_timezone(&New_York).date_naive())
    }

    fn session_at(&self, ts: Ts) -> Session {
        let d = self.trading_day_of(ts);
        if !self.is_trading_day(d) {
            return Session::Closed;
        }
        let b = self.session_bounds(d);
        if ts < b.pre_open || ts >= b.post_close {
            Session::Closed
        } else if ts < b.open {
            Session::Pre
        } else if ts < b.close {
            Session::Regular
        } else {
            Session::Post
        }
    }

    fn minute_of_session(&self, ts: Ts) -> Option<u16> {
        let d = self.trading_day_of(ts);
        if !self.is_trading_day(d) {
            return None;
        }
        let b = self.session_bounds(d);
        (ts >= b.open && ts < b.close).then(|| ts.minutes_since(b.open) as u16)
    }

    fn bucket_at(&self, ts: Ts, buckets: &[BucketWindow]) -> Option<BucketId> {
        let d = self.trading_day_of(ts);
        if !self.is_trading_day(d) {
            return None;
        }
        let b = self.session_bounds(d);
        if b.early_close
            && let Some(ph) = buckets
                .iter()
                .find(|w| w.id == BucketId::PowerHour && w.contains(ts, d, &b))
        {
            return Some(ph.id);
        }
        buckets.iter().find(|w| w.contains(ts, d, &b)).map(|w| w.id)
    }
}

#[cfg(test)]
mod tests;
