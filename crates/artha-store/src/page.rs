//! Pagination: page requests, pages and opaque cursors (docs/04 §1).
//!
//! A cursor is the hex encoding of `"<list>:<last key>"`. Clients treat it as opaque; the
//! store checks that a cursor is handed back to the list that issued it.

use crate::error::{StoreError, StoreResult};

/// Default page size (docs/04 §1).
pub const DEFAULT_LIMIT: u32 = 50;
/// Largest page size (docs/04 §1).
pub const MAX_LIMIT: u32 = 500;

/// A page request: size and the cursor returned with the previous page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    /// Requested size; `None` means [`DEFAULT_LIMIT`]; clamped to `1..=MAX_LIMIT`.
    pub limit: Option<u32>,
    /// Cursor of the previous page's last item; `None` for the first page.
    pub cursor: Option<String>,
    /// Items to skip before the page starts (after the cursor, when both are given); `None` = 0.
    pub offset: Option<u32>,
}

impl Page {
    /// The first page with the given size.
    pub fn first(limit: u32) -> Self {
        Self {
            limit: Some(limit),
            cursor: None,
            offset: None,
        }
    }

    /// The page after `cursor` with the given size.
    pub fn after(limit: u32, cursor: impl Into<String>) -> Self {
        Self {
            limit: Some(limit),
            cursor: Some(cursor.into()),
            offset: None,
        }
    }

    /// The effective page size.
    pub fn effective_limit(&self) -> u32 {
        self.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT)
    }
}

/// One page of results, newest first unless the query says otherwise.
#[derive(Debug, Clone, PartialEq)]
pub struct Paged<T> {
    /// Items of this page.
    pub items: Vec<T>,
    /// Cursor for the next page (`meta.next_cursor`); `None` on the last page.
    pub next_cursor: Option<String>,
    /// Items matching the filters in the whole list, ignoring the cursor, offset and limit (`meta.total`).
    pub total: u64,
}

/// Encodes the key `key` of list `list` as an opaque cursor.
pub(crate) fn encode(list: &str, key: &str) -> String {
    use std::fmt::Write as _;
    let raw = format!("{list}:{key}");
    let mut out = String::with_capacity(raw.len() * 2);
    for b in raw.bytes() {
        // Writing to a String cannot fail.
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Decodes a cursor issued by list `list` back into its key.
pub(crate) fn decode(list: &str, cursor: &str) -> StoreResult<String> {
    let bad = || StoreError::InvalidCursor(format!("not a cursor of `{list}`"));
    if !cursor.len().is_multiple_of(2) || cursor.is_empty() {
        return Err(bad());
    }
    let bytes = (0..cursor.len())
        .step_by(2)
        .map(|i| cursor.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()))
        .collect::<Option<Vec<u8>>>()
        .ok_or_else(bad)?;
    let raw = String::from_utf8(bytes).map_err(|_| bad())?;
    let (tag, key) = raw.split_once(':').ok_or_else(bad)?;
    if tag != list {
        return Err(bad());
    }
    Ok(key.to_owned())
}

/// Decodes an integer-keyed cursor.
pub(crate) fn decode_int(list: &str, cursor: &str) -> StoreResult<i64> {
    decode(list, cursor)?
        .parse()
        .map_err(|_| StoreError::InvalidCursor(format!("not a cursor of `{list}`")))
}

/// Separator of composite keys (unit separator; never part of a run id or RFC 3339 time).
pub(crate) const KEY_SEP: char = '\u{1f}';

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_round_trips_and_checks_its_list() {
        let c = encode("plans", "17");
        assert_eq!(decode_int("plans", &c).unwrap(), 17);
        assert!(matches!(decode("orders", &c), Err(StoreError::InvalidCursor(_))));
        assert!(decode("plans", "zz").is_err());
        assert!(decode("plans", "").is_err());
        assert!(decode("plans", "abc").is_err());
        let k = format!("2025-01-02T00:00:00Z{KEY_SEP}run_x");
        assert_eq!(decode("runs", &encode("runs", &k)).unwrap(), k);
    }

    #[test]
    fn limit_is_clamped() {
        assert_eq!(Page::default().effective_limit(), DEFAULT_LIMIT);
        assert_eq!(Page::first(0).effective_limit(), 1);
        assert_eq!(Page::first(10_000).effective_limit(), MAX_LIMIT);
    }
}
