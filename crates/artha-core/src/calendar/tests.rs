use super::*;
use crate::samples;

fn d(y: i32, m: u32, dd: u32) -> TradingDay {
    TradingDay::from_ymd(y, m, dd).unwrap()
}

fn utc(s: &str) -> Ts {
    Ts::parse_rfc3339(s).unwrap()
}

const CAL: UsEquityCalendar = UsEquityCalendar;

#[test]
fn normal_day_bounds_in_winter() {
    let b = CAL.session_bounds(d(2025, 1, 2));
    assert_eq!(b.pre_open, utc("2025-01-02T12:00:00Z"));
    assert_eq!(b.open, utc("2025-01-02T14:30:00Z"));
    assert_eq!(b.close, utc("2025-01-02T21:00:00Z"));
    assert_eq!(b.post_close, utc("2025-01-03T01:00:00Z"));
    assert_eq!(b.regular_minutes(), 390);
    assert!(!b.early_close);
    assert!(CAL.is_trading_day(d(2025, 1, 2)));
}

#[test]
fn early_close_after_thanksgiving() {
    let day = d(2025, 11, 28);
    assert!(CAL.is_trading_day(day));
    assert!(CAL.is_early_close(day));
    let b = CAL.session_bounds(day);
    assert_eq!(b.close, utc("2025-11-28T18:00:00Z"));
    assert_eq!(b.regular_minutes(), 210);
    assert_eq!(CAL.session_at(utc("2025-11-28T18:30:00Z")), Session::Post);
    assert_eq!(CAL.minute_of_session(utc("2025-11-28T17:59:00Z")), Some(209));
    assert_eq!(CAL.minute_of_session(utc("2025-11-28T18:00:00Z")), None);
}

#[test]
fn holidays_and_weekends() {
    assert!(!CAL.is_trading_day(d(2025, 12, 25)));
    assert!(!CAL.is_trading_day(d(2025, 11, 27)));
    assert!(!CAL.is_trading_day(d(2025, 1, 9)));
    assert!(!CAL.is_trading_day(d(2026, 7, 3)));
    assert!(!CAL.is_trading_day(d(2027, 3, 26)));
    assert!(!CAL.is_trading_day(d(2025, 1, 4)));
    assert_eq!(CAL.next_trading_day(d(2025, 12, 24)), d(2025, 12, 26));
    assert_eq!(CAL.prev_trading_day(d(2025, 12, 26)), d(2025, 12, 24));
    assert_eq!(CAL.next_trading_day(d(2025, 1, 3)), d(2025, 1, 6));
    assert_eq!(CAL.prev_trading_day(d(2024, 1, 2)), d(2023, 12, 29));
    assert_eq!(CAL.session_at(utc("2025-12-25T15:00:00Z")), Session::Closed);
    assert_eq!(CAL.minute_of_session(utc("2025-12-25T15:00:00Z")), None);
    assert_eq!(
        CAL.bucket_at(utc("2025-12-25T15:00:00Z"), &samples::bucket_windows()),
        None
    );
}

#[test]
fn table_counts() {
    for y in TABLE_FIRST_YEAR..=TABLE_LAST_YEAR {
        let n = HOLIDAYS.iter().filter(|h| h.0 == y).count();
        assert!((10..=11).contains(&n), "{y}: {n}");
    }
    for &(y, m, dd) in HOLIDAYS.iter().chain(EARLY_CLOSES) {
        assert!(!d(y, m, dd).is_weekend(), "{y}-{m}-{dd} is a weekend");
    }
}

#[test]
fn spring_forward_moves_the_open_one_hour_earlier_in_utc() {
    // DST began Sunday 2025-03-09.
    assert_eq!(
        CAL.session_bounds(d(2025, 3, 7)).open,
        utc("2025-03-07T14:30:00Z")
    );
    assert_eq!(
        CAL.session_bounds(d(2025, 3, 10)).open,
        utc("2025-03-10T13:30:00Z")
    );
    assert_eq!(
        CAL.session_bounds(d(2025, 3, 10)).close,
        utc("2025-03-10T20:00:00Z")
    );
    assert_eq!(
        CAL.session_bounds(d(2025, 3, 10)).pre_open,
        utc("2025-03-10T11:00:00Z")
    );
}

#[test]
fn fall_back_moves_the_open_one_hour_later_in_utc() {
    // DST ended Sunday 2025-11-02.
    assert_eq!(
        CAL.session_bounds(d(2025, 10, 31)).open,
        utc("2025-10-31T13:30:00Z")
    );
    assert_eq!(
        CAL.session_bounds(d(2025, 11, 3)).open,
        utc("2025-11-03T14:30:00Z")
    );
    assert_eq!(
        CAL.session_bounds(d(2025, 11, 3)).post_close,
        utc("2025-11-04T01:00:00Z")
    );
}

#[test]
fn sessions_and_days() {
    assert_eq!(CAL.session_at(utc("2025-01-02T11:59:59Z")), Session::Closed);
    assert_eq!(CAL.session_at(utc("2025-01-02T12:00:00Z")), Session::Pre);
    assert_eq!(CAL.session_at(utc("2025-01-02T14:30:00Z")), Session::Regular);
    assert_eq!(CAL.session_at(utc("2025-01-02T21:00:00Z")), Session::Post);
    assert_eq!(CAL.session_at(utc("2025-01-03T01:00:00Z")), Session::Closed);
    // 23:30 ET on 2 January is 04:30 UTC on 3 January.
    assert_eq!(CAL.trading_day_of(utc("2025-01-03T04:30:00Z")), d(2025, 1, 2));
    assert_eq!(CAL.trading_day_of(utc("2025-01-03T05:00:00Z")), d(2025, 1, 3));
}

#[test]
fn minute_of_session() {
    let open = utc("2025-01-02T14:30:00Z");
    assert_eq!(CAL.minute_of_session(open), Some(0));
    assert_eq!(CAL.minute_of_session(open.plus_ms(59_999)), Some(0));
    assert_eq!(CAL.minute_of_session(open.plus_minutes(61)), Some(61));
    assert_eq!(CAL.minute_of_session(open.plus_minutes(389)), Some(389));
    assert_eq!(CAL.minute_of_session(open.plus_minutes(390)), None);
    assert_eq!(CAL.minute_of_session(open.plus_ms(-1)), None);
}

#[test]
fn bucket_at_default_windows() {
    let w = samples::bucket_windows();
    let open = utc("2025-01-02T14:30:00Z");
    assert_eq!(
        CAL.bucket_at(open.plus_minutes(-60), &w),
        Some(BucketId::Premarket)
    );
    assert_eq!(CAL.bucket_at(open, &w), Some(BucketId::Open));
    assert_eq!(CAL.bucket_at(open.plus_minutes(59), &w), Some(BucketId::Open));
    assert_eq!(
        CAL.bucket_at(open.plus_minutes(60), &w),
        Some(BucketId::LateMorning)
    );
    assert_eq!(
        CAL.bucket_at(open.plus_minutes(240), &w),
        Some(BucketId::Observation)
    );
    assert_eq!(
        CAL.bucket_at(open.plus_minutes(380), &w),
        Some(BucketId::PowerHour)
    );
    // After the close the wrapping Overnight window applies, and before 07:00 ET too.
    assert_eq!(
        CAL.bucket_at(open.plus_minutes(390), &w),
        Some(BucketId::Overnight)
    );
    assert_eq!(
        CAL.bucket_at(utc("2025-01-02T08:00:00Z"), &w),
        Some(BucketId::Overnight)
    );
    assert_eq!(CAL.bucket_at(open, &[]), None);
}

#[test]
fn bucket_at_on_an_early_close() {
    let w = samples::bucket_windows();
    // 2025-11-28 closes at 13:00 ET (18:00 UTC).
    assert_eq!(
        CAL.bucket_at(utc("2025-11-28T16:00:00Z"), &w),
        Some(BucketId::LateMorning)
    );
    assert_eq!(
        CAL.bucket_at(utc("2025-11-28T16:45:00Z"), &w),
        Some(BucketId::Midday)
    );
    // PowerHour becomes 12:00-13:00 ET and wins over Midday.
    assert_eq!(
        CAL.bucket_at(utc("2025-11-28T17:00:00Z"), &w),
        Some(BucketId::PowerHour)
    );
    assert_eq!(
        CAL.bucket_at(utc("2025-11-28T17:55:00Z"), &w),
        Some(BucketId::PowerHour)
    );
    // Overnight starts 10 minutes before the close; PowerHour still wins until the close.
    assert_eq!(
        CAL.bucket_at(utc("2025-11-28T18:05:00Z"), &w),
        Some(BucketId::Overnight)
    );
    let b = CAL.session_bounds(d(2025, 11, 28));
    let obs = w.iter().find(|x| x.id == BucketId::Observation).unwrap();
    let (s, e) = obs.effective(d(2025, 11, 28), &b);
    assert!(e <= s, "Observation is empty on an early close");
    let ph = w.iter().find(|x| x.id == BucketId::PowerHour).unwrap();
    assert_eq!(
        ph.entry_deadline(d(2025, 11, 28), &b),
        utc("2025-11-28T17:40:00Z")
    );
}

#[test]
fn fixed_clock() {
    assert_eq!(FixedClock(Ts(5)).now(), Ts(5));
}
