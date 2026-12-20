//! Conversions between core values and SQLite columns.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::{StoreError, StoreResult};

/// A `u64` as an SQLite integer; fails above `i64::MAX`.
pub(crate) fn int(v: u64) -> StoreResult<i64> {
    i64::try_from(v).map_err(|_| StoreError::OutOfRange(format!("{v} exceeds i64")))
}

/// An SQLite integer as a `u64`; fails when negative.
pub(crate) fn uint(v: i64) -> StoreResult<u64> {
    u64::try_from(v).map_err(|_| StoreError::OutOfRange(format!("{v} is negative")))
}

/// An SQLite integer as a `u32`; fails when out of range.
pub(crate) fn uint32(v: i64) -> StoreResult<u32> {
    u32::try_from(v).map_err(|_| StoreError::OutOfRange(format!("{v} does not fit u32")))
}

/// The JSON text of a value.
pub(crate) fn to_json<T: Serialize + ?Sized>(v: &T) -> StoreResult<String> {
    Ok(serde_json::to_string(v)?)
}

/// A value from its JSON text.
pub(crate) fn from_json<T: DeserializeOwned>(s: &str) -> StoreResult<T> {
    Ok(serde_json::from_str(s)?)
}

/// The wire string of a unit enum or string newtype (`"open"`, `"filled"`, `"2025-01-02"`).
pub(crate) fn wire_str<T: Serialize + ?Sized>(v: &T) -> StoreResult<String> {
    match serde_json::to_value(v)? {
        serde_json::Value::String(s) => Ok(s),
        other => Err(StoreError::OutOfRange(format!(
            "expected a string form, got {other}"
        ))),
    }
}
