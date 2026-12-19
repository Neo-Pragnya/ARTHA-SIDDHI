//! Time: `Ts` (epoch milliseconds, UTC), `TradingDay`, `Session`, `Timeframe`, `BucketId` (docs/03 §2).

use crate::error::CoreError;
use chrono::{DateTime, Datelike, NaiveDate, SecondsFormat, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

/// Milliseconds in one second.
pub const SECOND_MS: i64 = 1_000;
/// Milliseconds in one minute.
pub const MINUTE_MS: i64 = 60 * SECOND_MS;
/// Milliseconds in one hour.
pub const HOUR_MS: i64 = 60 * MINUTE_MS;
/// Milliseconds in one day.
pub const DAY_MS: i64 = 24 * HOUR_MS;

/// Instant in epoch milliseconds, UTC. Wire form: RFC 3339 UTC with milliseconds (`2025-01-02T14:30:00.000Z`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[cfg_attr(
    feature = "openapi",
    schema(value_type = String, format = DateTime, example = "2025-01-02T14:30:00.000Z")
)]
pub struct Ts(pub i64);

impl Ts {
    /// The Unix epoch.
    pub const EPOCH: Ts = Ts(0);

    /// Builds a `Ts` from epoch milliseconds.
    pub const fn from_millis(ms: i64) -> Self {
        Self(ms)
    }

    /// Epoch milliseconds.
    pub const fn millis(self) -> i64 {
        self.0
    }

    /// This instant plus `ms` milliseconds.
    #[must_use]
    pub const fn plus_ms(self, ms: i64) -> Self {
        Self(self.0 + ms)
    }

    /// This instant plus `n` minutes.
    #[must_use]
    pub const fn plus_minutes(self, n: i64) -> Self {
        Self(self.0 + n * MINUTE_MS)
    }

    /// Signed milliseconds from `earlier` to `self`.
    pub const fn ms_since(self, earlier: Ts) -> i64 {
        self.0 - earlier.0
    }

    /// Whole minutes from `earlier` to `self` (truncated toward negative infinity).
    pub const fn minutes_since(self, earlier: Ts) -> i64 {
        (self.0 - earlier.0).div_euclid(MINUTE_MS)
    }

    /// This instant rounded down to the start of its minute.
    #[must_use]
    pub const fn floor_minute(self) -> Self {
        Self(self.0 - self.0.rem_euclid(MINUTE_MS))
    }

    /// Converts from a chrono UTC date-time (sub-millisecond precision is dropped).
    pub fn from_utc(dt: DateTime<Utc>) -> Self {
        Self(dt.timestamp_millis())
    }

    /// Converts to a chrono UTC date-time; `None` only for instants outside chrono's range.
    pub fn to_utc(self) -> Option<DateTime<Utc>> {
        DateTime::from_timestamp_millis(self.0)
    }

    /// RFC 3339 UTC with milliseconds, e.g. `2025-01-02T14:30:00.000Z`.
    pub fn to_rfc3339(self) -> String {
        match self.to_utc() {
            Some(dt) => dt.to_rfc3339_opts(SecondsFormat::Millis, true),
            None => format!("invalid-ts({})", self.0),
        }
    }

    /// Parses any RFC 3339 instant (any offset) into UTC milliseconds.
    pub fn parse_rfc3339(s: &str) -> Result<Self, CoreError> {
        DateTime::parse_from_rfc3339(s)
            .map(|dt| Self(dt.timestamp_millis()))
            .map_err(|e| CoreError::InvalidInput(format!("bad timestamp {s:?}: {e}")))
    }
}

impl std::ops::Sub for Ts {
    type Output = i64;
    /// Signed difference in milliseconds.
    fn sub(self, rhs: Ts) -> i64 {
        self.0 - rhs.0
    }
}

impl fmt::Display for Ts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_rfc3339())
    }
}

impl FromStr for Ts {
    type Err = CoreError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse_rfc3339(s)
    }
}

impl Serialize for Ts {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.to_utc() {
            Some(dt) => s.serialize_str(&dt.to_rfc3339_opts(SecondsFormat::Millis, true)),
            None => Err(serde::ser::Error::custom(format!(
                "timestamp {} out of range",
                self.0
            ))),
        }
    }
}

impl<'de> Deserialize<'de> for Ts {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Ts::parse_rfc3339(&s).map_err(serde::de::Error::custom)
    }
}

/// A calendar date of the America/New_York trading calendar. Wire form: `2025-01-02`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "openapi", schema(value_type = String, format = Date, example = "2025-01-02"))]
#[serde(transparent)]
pub struct TradingDay(pub NaiveDate);

impl TradingDay {
    /// Builds a day from year, month and day; `None` if the date does not exist.
    pub fn from_ymd(y: i32, m: u32, d: u32) -> Option<Self> {
        NaiveDate::from_ymd_opt(y, m, d).map(Self)
    }

    /// The underlying chrono date.
    pub fn date(self) -> NaiveDate {
        self.0
    }

    /// The next calendar date (not necessarily a trading day).
    #[must_use]
    pub fn succ(self) -> Self {
        Self(self.0.succ_opt().unwrap_or(self.0))
    }

    /// The previous calendar date (not necessarily a trading day).
    #[must_use]
    pub fn pred(self) -> Self {
        Self(self.0.pred_opt().unwrap_or(self.0))
    }

    /// True on Saturday and Sunday.
    pub fn is_weekend(self) -> bool {
        matches!(self.0.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun)
    }
}

impl fmt::Display for TradingDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.format("%Y-%m-%d"))
    }
}

impl FromStr for TradingDay {
    type Err = CoreError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        NaiveDate::parse_from_str(s, "%Y-%m-%d")
            .map(Self)
            .map_err(|e| CoreError::InvalidInput(format!("bad trading day {s:?}: {e}")))
    }
}

/// Part of the trading day an instant falls in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Session {
    /// Pre-market, 07:00–09:30 ET (synthetic).
    Pre,
    /// Regular session, 09:30–16:00 ET (13:00 on early closes).
    Regular,
    /// Post-market, from the close to 20:00 ET.
    Post,
    /// No session.
    Closed,
}

/// Bar timeframe. Wire form: `"1m"`, `"5m"`, `"15m"`, `"1d"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum Timeframe {
    /// One minute.
    #[serde(rename = "1m")]
    M1,
    /// Five minutes.
    #[serde(rename = "5m")]
    M5,
    /// Fifteen minutes.
    #[serde(rename = "15m")]
    M15,
    /// One regular session.
    #[serde(rename = "1d")]
    D1,
}

impl Timeframe {
    /// All timeframes, shortest first.
    pub const ALL: [Timeframe; 4] = [Timeframe::M1, Timeframe::M5, Timeframe::M15, Timeframe::D1];

    /// The wire string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::M1 => "1m",
            Self::M5 => "5m",
            Self::M15 => "15m",
            Self::D1 => "1d",
        }
    }

    /// Length in minutes for intraday timeframes; `None` for `D1` (session length varies).
    pub fn minutes(self) -> Option<u32> {
        match self {
            Self::M1 => Some(1),
            Self::M5 => Some(5),
            Self::M15 => Some(15),
            Self::D1 => None,
        }
    }
}

impl fmt::Display for Timeframe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Timeframe {
    type Err = CoreError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|t| t.as_str() == s)
            .ok_or_else(|| CoreError::InvalidInput(format!("unknown timeframe {s:?}")))
    }
}

/// Capital bucket of the trading day (docs/09).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum BucketId {
    /// Pre-market.
    Premarket,
    /// The opening period.
    Open,
    /// Late morning.
    LateMorning,
    /// Midday.
    Midday,
    /// Observation window before the afternoon.
    Observation,
    /// Afternoon.
    Afternoon,
    /// The last hour.
    PowerHour,
    /// Held overnight.
    Overnight,
}

impl BucketId {
    /// All buckets in the order of the day.
    pub const ALL: [BucketId; 8] = [
        BucketId::Premarket,
        BucketId::Open,
        BucketId::LateMorning,
        BucketId::Midday,
        BucketId::Observation,
        BucketId::Afternoon,
        BucketId::PowerHour,
        BucketId::Overnight,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ts_formats_with_millis_and_z() {
        let ts = Ts::parse_rfc3339("2025-01-02T14:30:00Z").unwrap();
        assert_eq!(ts.to_rfc3339(), "2025-01-02T14:30:00.000Z");
        assert_eq!(
            serde_json::to_string(&ts).unwrap(),
            "\"2025-01-02T14:30:00.000Z\""
        );
        let ts2 = ts.plus_ms(123);
        assert_eq!(ts2.to_string(), "2025-01-02T14:30:00.123Z");
    }

    #[test]
    fn ts_parses_offsets_into_utc() {
        let a = Ts::parse_rfc3339("2025-01-02T09:30:00-05:00").unwrap();
        let b = Ts::parse_rfc3339("2025-01-02T14:30:00.000Z").unwrap();
        assert_eq!(a, b);
        assert!(Ts::parse_rfc3339("2025-01-02 14:30").is_err());
        let back: Ts = serde_json::from_str("\"2025-01-02T14:30:00.000Z\"").unwrap();
        assert_eq!(back, b);
    }

    #[test]
    fn ts_arithmetic() {
        let t = Ts(10 * MINUTE_MS + 5);
        assert_eq!(t.floor_minute(), Ts(10 * MINUTE_MS));
        assert_eq!(t.plus_minutes(2).minutes_since(t), 2);
        assert_eq!(Ts(-1).floor_minute(), Ts(-MINUTE_MS));
        assert_eq!(t - Ts(5), 10 * MINUTE_MS);
        let dt = t.to_utc().unwrap();
        assert_eq!(Ts::from_utc(dt), t);
    }

    #[test]
    fn trading_day_wire_form() {
        let d = TradingDay::from_ymd(2025, 1, 2).unwrap();
        assert_eq!(serde_json::to_string(&d).unwrap(), "\"2025-01-02\"");
        assert_eq!("2025-01-02".parse::<TradingDay>().unwrap(), d);
        assert_eq!(d.succ().to_string(), "2025-01-03");
        assert!(TradingDay::from_ymd(2025, 1, 4).unwrap().is_weekend());
    }

    #[test]
    fn timeframe_wire_strings() {
        for tf in Timeframe::ALL {
            let s = serde_json::to_string(&tf).unwrap();
            assert_eq!(s, format!("\"{}\"", tf.as_str()));
            assert_eq!(serde_json::from_str::<Timeframe>(&s).unwrap(), tf);
            assert_eq!(tf.as_str().parse::<Timeframe>().unwrap(), tf);
        }
        assert_eq!(
            serde_json::to_string(&BucketId::LateMorning).unwrap(),
            "\"late_morning\""
        );
        assert_eq!(serde_json::to_string(&Session::Pre).unwrap(), "\"pre\"");
    }
}
