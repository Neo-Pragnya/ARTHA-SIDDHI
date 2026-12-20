//! Matching expectations against rows (docs/11 §10).
//!
//! An expectation passes when the number of rows of its kind that match **every** key lies in its
//! `count` (default: at least one). A key is a dotted path into the row (`outcome.p_target.status`,
//! `check.daily_loss_limit.value`); its value is matched as follows:
//!
//! - a plain value: equal. Numbers are equal within [`EPS`] (half a micro-unit, so money is exact to
//!   the micro-dollar); arrays element by element; strings exactly.
//! - `{ min = a, max = b }` (either may be left out): inclusive range, with the same tolerance.
//! - `{ one_of = [..] }`, `{ contains = x }` (array element or substring), `{ not = x }`,
//!   `{ absent = true }` (missing or null), `{ approx = x, tol = t }`.
//!
//! The special key `at = { day_offset, minute }` keeps, of the rows that match the other selector
//! keys, only the last one at or before that instant (a state "at a stated time").

use super::file::Expect;
use super::rows::{Row, RunRecord};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// Tolerance of a numeric equality: half a micro-unit.
pub const EPS: f64 = 5e-7;

/// Keys that pick rows rather than state a result; used to show the nearest row when an
/// expectation fails.
const SELECTORS: [&str; 16] = [
    "symbol",
    "strategy",
    "role",
    "side",
    "subject_kind",
    "plan",
    "id",
    "order",
    "day_offset",
    "kind",
    "type",
    "code",
    "shadow",
    "exit",
    "subject",
    "seq",
];

/// The result of one expectation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ExpectResult {
    /// Row kind.
    pub kind: String,
    /// `main` or `control`.
    pub run: String,
    /// The rule stated.
    pub note: String,
    /// True when it held.
    pub passed: bool,
    /// Rows that matched every key.
    pub matched: usize,
    /// The count required (`{"min": 1}` by default).
    pub count: Value,
    /// The keys and their expected values.
    #[schema(value_type = Object)]
    pub expected: BTreeMap<String, Value>,
    /// The observed values at those keys, from the first matching row (or, when none matched, the
    /// first row that matched the selector keys); a string when no row came close.
    pub observed: Value,
}

/// Looks up a dotted path (`a.b.0.c`). A key may itself contain dots (evidence keys such as
/// `evidence.intraday.rvol_tod`): at each level the shortest key that exists is taken first.
pub fn lookup<'a>(row: &'a Row, path: &str) -> Option<&'a Value> {
    if let Some(v) = row.get(path) {
        return Some(v);
    }
    let parts: Vec<&str> = path.split('.').collect();
    (1..=parts.len()).find_map(|i| {
        let v = row.get(&parts[..i].join("."))?;
        descend(v, &parts[i..])
    })
}

fn descend<'a>(v: &'a Value, parts: &[&str]) -> Option<&'a Value> {
    if parts.is_empty() {
        return Some(v);
    }
    match v {
        Value::Object(m) => {
            (1..=parts.len()).find_map(|i| descend(m.get(&parts[..i].join("."))?, &parts[i..]))
        }
        Value::Array(a) => descend(a.get(parts[0].parse::<usize>().ok()?)?, &parts[1..]),
        _ => None,
    }
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64()
}

/// Plain equality with the numeric tolerance.
pub fn equal(expected: &Value, observed: &Value) -> bool {
    match (expected, observed) {
        (Value::Number(a), Value::Number(b)) => match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => (x - y).abs() <= EPS,
            _ => false,
        },
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| equal(x, y)),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, x)| b.get(k).is_some_and(|y| equal(x, y)))
        }
        (a, b) => a == b,
    }
}

fn is_operator(m: &Map<String, Value>) -> bool {
    !m.is_empty()
        && m.keys().all(|k| {
            matches!(
                k.as_str(),
                "min" | "max" | "one_of" | "contains" | "not" | "absent" | "approx" | "tol"
            )
        })
}

/// True when `observed` satisfies `expected` (a value or an operator table).
pub fn matches(expected: &Value, observed: Option<&Value>) -> bool {
    if let Value::Object(m) = expected
        && is_operator(m)
    {
        let present = observed.filter(|v| !v.is_null());
        if let Some(a) = m.get("absent") {
            return a.as_bool().unwrap_or(true) == present.is_none();
        }
        let Some(o) = present else {
            return false;
        };
        if let Some(lo) = m.get("min").and_then(num)
            && !num(o).is_some_and(|x| x >= lo - EPS)
        {
            return false;
        }
        if let Some(hi) = m.get("max").and_then(num)
            && !num(o).is_some_and(|x| x <= hi + EPS)
        {
            return false;
        }
        if let Some(Value::Array(opts)) = m.get("one_of")
            && !opts.iter().any(|x| equal(x, o))
        {
            return false;
        }
        if let Some(c) = m.get("contains") {
            let ok = match (o, c) {
                (Value::Array(a), _) => a.iter().any(|x| equal(c, x)),
                (Value::String(s), Value::String(sub)) => s.contains(sub.as_str()),
                _ => false,
            };
            if !ok {
                return false;
            }
        }
        if let Some(n) = m.get("not")
            && equal(n, o)
        {
            return false;
        }
        if let Some(a) = m.get("approx").and_then(num) {
            let tol = m.get("tol").and_then(num).unwrap_or(EPS);
            if !num(o).is_some_and(|x| (x - a).abs() <= tol) {
                return false;
            }
        }
        return true;
    }
    observed.is_some_and(|o| equal(expected, o))
}

fn count_ok(count: &Value, n: usize) -> bool {
    match count {
        Value::Number(_) => count.as_u64() == Some(n as u64),
        other => matches(other, Some(&json!(n))),
    }
}

fn row_matches(row: &Row, keys: &BTreeMap<String, Value>) -> bool {
    keys.iter().all(|(k, v)| matches(v, lookup(row, k)))
}

fn observed_at(row: &Row, keys: &BTreeMap<String, Value>) -> Value {
    let mut m = Map::new();
    for k in keys.keys() {
        m.insert(k.clone(), lookup(row, k).cloned().unwrap_or(Value::Null));
    }
    Value::Object(m)
}

/// Evaluates one expectation on a run.
pub fn evaluate(e: &Expect, rec: &RunRecord) -> ExpectResult {
    let run = e.run.clone().unwrap_or_else(|| "main".into());
    let count = e.count.clone().unwrap_or_else(|| json!({ "min": 1 }));
    let mut keys = e.fields.clone();
    let at = keys.remove("at");
    let result = |passed: bool, matched: usize, observed: Value| ExpectResult {
        kind: e.kind.clone(),
        run: run.clone(),
        note: e.note.clone(),
        passed,
        matched,
        count: count.clone(),
        expected: e.fields.clone(),
        observed,
    };
    let Some(mut rows) = (if e.kind == "unit" { None } else { rec.rows(&e.kind) }) else {
        return result(false, 0, json!(format!("unknown row kind {}", e.kind)));
    };
    let selectors: BTreeMap<String, Value> = keys
        .iter()
        .filter(|(k, _)| SELECTORS.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if let Some(at) = at {
        let day = at.get("day_offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let minute = at.get("minute").and_then(Value::as_i64).unwrap_or(0);
        let Some(t) = rec.at(day, minute) else {
            return result(false, 0, json!(format!("no reported session {day}")));
        };
        let last = rows
            .iter()
            .rfind(|r| {
                row_matches(r, &selectors)
                    && lookup(r, "ts").and_then(Value::as_i64).is_some_and(|x| x <= t.0)
            })
            .cloned();
        rows = last.into_iter().collect();
    }
    evaluate_rows(&rows, &keys, &selectors, &count, &e.kind, result)
}

/// Evaluates keys against given rows (also used for unit cases, whose function returns rows).
pub fn evaluate_rows(
    rows: &[Row],
    keys: &BTreeMap<String, Value>,
    selectors: &BTreeMap<String, Value>,
    count: &Value,
    kind: &str,
    result: impl Fn(bool, usize, Value) -> ExpectResult,
) -> ExpectResult {
    let matched: Vec<&Row> = rows.iter().filter(|r| row_matches(r, keys)).collect();
    let n = matched.len();
    let passed = count_ok(count, n);
    let observed = if let Some(r) = matched.first() {
        observed_at(r, keys)
    } else if let Some(r) = rows.iter().find(|r| row_matches(r, selectors)) {
        observed_at(r, keys)
    } else {
        let sel: Vec<String> = selectors.iter().map(|(k, v)| format!("{k}={v}")).collect();
        json!(format!(
            "no {kind} row{} ({} {kind} rows in the run)",
            if sel.is_empty() {
                String::new()
            } else {
                format!(" with {}", sel.join(", "))
            },
            rows.len()
        ))
    };
    result(passed, n, observed)
}

/// The selector subset of an expectation's keys.
pub fn selectors_of(keys: &BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    keys.iter()
        .filter(|(k, _)| SELECTORS.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matchers() {
        assert!(matches(&json!(49.12), Some(&json!(49.120_000_1))));
        assert!(!matches(&json!(49.12), Some(&json!(49.121))));
        assert!(matches(&json!({"min": 1, "max": 2}), Some(&json!(1.5))));
        assert!(!matches(&json!({"min": 1}), Some(&json!(0.5))));
        assert!(!matches(&json!({"min": 1}), None));
        assert!(matches(&json!({"one_of": ["a", "b"]}), Some(&json!("b"))));
        assert!(matches(&json!({"contains": "x"}), Some(&json!(["x", "y"]))));
        assert!(matches(&json!({"contains": "lo"}), Some(&json!("hello"))));
        assert!(matches(&json!({"not": 3}), Some(&json!(4))));
        assert!(matches(&json!({"absent": true}), Some(&Value::Null)));
        assert!(matches(&json!({"absent": true}), None));
        assert!(!matches(&json!({"absent": true}), Some(&json!(1))));
        assert!(matches(&json!({"approx": 1.0, "tol": 0.1}), Some(&json!(1.05))));
        assert!(matches(&json!(["a"]), Some(&json!(["a"]))));
        assert!(count_ok(&json!(0), 0) && !count_ok(&json!(0), 1));
        assert!(count_ok(&json!({"min": 2, "max": 3}), 3));
    }

    #[test]
    fn dotted_lookup() {
        let row: Row = serde_json::from_value(json!({"a": {"b": [1, {"c": 2}]}, "x.y": 3})).unwrap();
        assert_eq!(lookup(&row, "a.b.1.c"), Some(&json!(2)));
        assert_eq!(lookup(&row, "x.y"), Some(&json!(3)));
        assert_eq!(lookup(&row, "a.z"), None);
    }

    #[test]
    fn keys_with_dots_inside_objects() {
        let row: Row = serde_json::from_value(json!({
            "evidence": {"intraday.rvol_tod": {"value": 1.5, "norm": null}}
        }))
        .unwrap();
        assert_eq!(
            lookup(&row, "evidence.intraday.rvol_tod.value"),
            Some(&json!(1.5))
        );
        assert_eq!(
            lookup(&row, "evidence.intraday.rvol_tod.norm"),
            Some(&Value::Null)
        );
        assert!(lookup(&row, "evidence.intraday.rvol_tod").is_some_and(Value::is_object));
        assert_eq!(lookup(&row, "evidence.intraday.missing"), None);
    }
}
