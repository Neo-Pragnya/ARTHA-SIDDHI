//! Scheduling by virtual time: the session in progress, the minute, the bucket, `flat_by` and when
//! a focused scan is due (docs/02 §4, docs/08 §2). Time advances only by input events.

use artha_core::calendar::{Calendar, SessionBounds, UsEquityCalendar, et_instant};
use artha_core::config::Policy;
use artha_core::config::policy::EARLY_CLOSE_CUT_MIN;
use artha_core::time::{BucketId, MINUTE_MS, TradingDay, Ts};

/// Minutes between focused scans (docs/02 §4: `scan_interval`, default 5 min). Not configurable in
/// Phase 1: no configuration type carries it.
pub const SCAN_INTERVAL_MIN: u16 = 5;

/// The kernel's notion of "now" and of the session it is in.
#[derive(Debug, Clone)]
pub(crate) struct DayClock {
    /// Time of the last input event stepped.
    pub now: Option<Ts>,
    /// The trading day of the session in progress (set at `SessionOpen`, kept after the close).
    pub day: Option<TradingDay>,
    /// Session bounds of `day`.
    pub bounds: Option<SessionBounds>,
    /// `Policy::flat_by` on `day`; on an early close at most 10 minutes before the close.
    pub flat_by: Ts,
    /// Bucket at `now` (`Calendar::bucket_at`, enabled or not).
    pub bucket: Option<BucketId>,
    /// True between `SessionOpen` and `SessionClose`.
    pub in_session: bool,
    /// Sessions closed so far in this run.
    pub sessions_done: u32,
    /// Start of the previous session's regular open (look-back for catalysts), if known.
    pub prev_open: Option<Ts>,
}

impl DayClock {
    /// A clock before the first session.
    pub(crate) fn new() -> Self {
        Self {
            now: None,
            day: None,
            bounds: None,
            flat_by: Ts::EPOCH,
            bucket: None,
            in_session: false,
            sessions_done: 0,
            prev_open: None,
        }
    }

    /// Starts the session of `day`.
    pub(crate) fn open(&mut self, day: TradingDay, policy: &Policy) {
        let cal = UsEquityCalendar;
        if let Some(b) = self.bounds {
            self.prev_open = Some(b.open);
        } else {
            self.prev_open = Some(cal.session_bounds(cal.prev_trading_day(day)).open);
        }
        let b = cal.session_bounds(day);
        let (h, m) = policy.flat_by;
        let mut flat_by = et_instant(day, u32::from(h), u32::from(m));
        if b.early_close {
            flat_by = flat_by.min(b.close.plus_ms(-EARLY_CLOSE_CUT_MIN * MINUTE_MS));
        }
        self.flat_by = flat_by.min(b.close);
        self.day = Some(day);
        self.bounds = Some(b);
        self.in_session = true;
    }

    /// Ends the session in progress.
    pub(crate) fn close(&mut self) {
        self.in_session = false;
        self.sessions_done += 1;
    }

    /// Regular minutes completed at `ts` (1 at 09:31, 390 at 16:00); `None` outside `(open, close]`.
    pub(crate) fn minute(&self, ts: Ts) -> Option<u16> {
        let b = self.bounds?;
        (self.in_session && ts > b.open && ts <= b.close).then(|| ts.minutes_since(b.open) as u16)
    }

    /// Length of the regular session in minutes (390, or 210 on an early close).
    pub(crate) fn session_len(&self) -> u16 {
        self.bounds.map_or(390, |b| b.regular_minutes())
    }

    /// True when a focused scan is due at `ts`: every `SCAN_INTERVAL_MIN` completed regular minutes.
    /// The kernel also scans at a bucket start inside the regular session.
    pub(crate) fn scan_due(&self, ts: Ts) -> bool {
        self.minute(ts)
            .is_some_and(|m| m >= SCAN_INTERVAL_MIN && m.is_multiple_of(SCAN_INTERVAL_MIN))
    }

    /// Moves the bucket to the one at `ts`; returns `(from, to)` when it changed.
    pub(crate) fn update_bucket(
        &mut self,
        ts: Ts,
        policy: &Policy,
    ) -> Option<(Option<BucketId>, Option<BucketId>)> {
        let to = UsEquityCalendar.bucket_at(ts, &policy.buckets);
        (to != self.bucket).then(|| {
            let from = self.bucket;
            self.bucket = to;
            (from, to)
        })
    }

    /// The trading day after the session in progress (settlement date of a sale).
    pub(crate) fn next_day(&self) -> Option<TradingDay> {
        self.day.map(|d| UsEquityCalendar.next_trading_day(d))
    }
}
