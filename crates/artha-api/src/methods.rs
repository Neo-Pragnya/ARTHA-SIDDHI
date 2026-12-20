//! Backtest methods (docs/11 §4.4, WP-46): `--set` overrides by dotted path, `--sweep` grids,
//! `--strategies` (enable only these) and the pairing check of `artha compare`.
//!
//! A set is `(key, value)`. The key is a dotted path into the run configuration as it serialises:
//! a section (`market`, `policy`, `strategies`, `siddhi`, `screener`) followed by field names, or one
//! of the top-level fields `sessions`, `start_day`, `burn_in_sessions`, `starting_cash`. Inside an
//! array a segment picks the element whose `id` equals it, or the element at that index. In the
//! strategies section `strategies.<id>.<field>` reaches the playbook's entry, and a field the entry
//! does not have is looked up in its `params`. A key that names nothing fails with the nearest
//! existing keys. Sets apply after the presets and the section overrides, in the order given.

use crate::error::{ApiError, ApiResult};
use crate::state::RunDefaults;
use artha_core::run::RunConfig;
use serde_json::Value;

/// The run configuration's sections a set may address.
pub const SECTIONS: [&str; 5] = ["market", "policy", "strategies", "siddhi", "screener"];
/// The top-level run fields a set may address.
pub const TOP_LEVEL: [&str; 4] = ["sessions", "start_day", "burn_in_sessions", "starting_cash"];
/// Top-level fields a set may not change, with the reason.
const FIXED: [(&str, &str); 6] = [
    ("seed", "seeds are chosen with --seeds"),
    ("id", "the run id is assigned"),
    ("mode", "the mode follows the command"),
    ("env", "the environment follows the mode"),
    ("config_hash", "the hash is computed"),
    ("label", "the label is given with --label"),
];
/// Most points one sweep may have.
pub const MAX_SWEEP_POINTS: usize = 64;

/// One override: dotted key and JSON value.
pub type Set = (String, Value);

/// A value as typed on the command line: JSON when it parses (`true`, `0.5`, `[1,2]`, `"x"`),
/// otherwise the text itself as a string (`2025-03-03`, `orb_long`).
pub fn parse_value(s: &str) -> Value {
    serde_json::from_str(s.trim()).unwrap_or_else(|_| Value::String(s.trim().to_owned()))
}

/// Parses `key=value`.
pub fn parse_set(s: &str) -> ApiResult<Set> {
    let (k, v) = s
        .split_once('=')
        .ok_or_else(|| ApiError::unprocessable(format!("--set {s}: expected key=value")))?;
    let k = k.trim();
    if k.is_empty() {
        return Err(ApiError::unprocessable(format!("--set {s}: the key is empty")));
    }
    Ok((k.to_owned(), parse_value(v)))
}

/// Splits on commas outside brackets, braces and quotes.
fn split_top(s: &str) -> Vec<&str> {
    let (mut depth, mut quoted, mut start) = (0i32, false, 0usize);
    let mut out = Vec::new();
    for (i, c) in s.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '[' | '{' if !quoted => depth += 1,
            ']' | '}' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

/// Parses `key=v1,v2,…` (values as in [`parse_value`]; commas inside `[…]`, `{…}` or quotes do not split).
pub fn parse_sweep(s: &str) -> ApiResult<(String, Vec<Value>)> {
    let (k, v) = s
        .split_once('=')
        .ok_or_else(|| ApiError::unprocessable(format!("--sweep {s}: expected key=v1,v2,…")))?;
    let values: Vec<Value> = split_top(v).into_iter().map(parse_value).collect();
    if k.trim().is_empty() || values.is_empty() {
        return Err(ApiError::unprocessable(format!(
            "--sweep {s}: expected key=v1,v2,…"
        )));
    }
    Ok((k.trim().to_owned(), values))
}

/// The grid of sweeps: every combination, the first key varying slowest. One empty point when
/// there is no sweep. More than [`MAX_SWEEP_POINTS`] points is refused.
pub fn grid(sweeps: &[(String, Vec<Value>)]) -> ApiResult<Vec<Vec<Set>>> {
    let n: usize = sweeps.iter().map(|(_, v)| v.len()).product();
    if n > MAX_SWEEP_POINTS {
        return Err(ApiError::unprocessable(format!(
            "the sweep has {n} points; at most {MAX_SWEEP_POINTS}"
        )));
    }
    let mut points: Vec<Vec<Set>> = vec![Vec::new()];
    for (k, values) in sweeps {
        points = points
            .into_iter()
            .flat_map(|p| {
                values.iter().map(move |v| {
                    let mut q = p.clone();
                    q.push((k.clone(), v.clone()));
                    q
                })
            })
            .collect();
    }
    Ok(points)
}

/// Sets enabling exactly the playbooks in `ids` (`--strategies a,b`); an unknown id is refused.
pub fn only_strategies(defaults: &RunDefaults, ids: &[String]) -> ApiResult<Vec<Set>> {
    let known: Vec<&str> = defaults
        .strategies
        .strategies
        .iter()
        .map(|s| s.id.as_str())
        .collect();
    for id in ids {
        if !known.contains(&id.as_str()) {
            return Err(ApiError::unprocessable(format!(
                "--strategies: unknown playbook {id}; known: {}",
                known.join(", ")
            )));
        }
    }
    Ok(known
        .iter()
        .map(|k| {
            (
                format!("strategies.{k}.enabled"),
                Value::Bool(ids.iter().any(|i| i == k)),
            )
        })
        .collect())
}

/// The first segment of a key and the rest.
pub fn head(key: &str) -> (&str, &str) {
    key.split_once('.').unwrap_or((key, ""))
}

/// Refuses a key whose first segment is neither a section nor a settable top-level field.
pub fn check_head(key: &str, all: &[String]) -> ApiResult<()> {
    let (h, _) = head(key);
    if let Some((_, why)) = FIXED.iter().find(|(f, _)| *f == h) {
        return Err(ApiError::unprocessable(format!("--set {key}: {why}")));
    }
    if SECTIONS.contains(&h) || TOP_LEVEL.contains(&h) {
        return Ok(());
    }
    Err(unknown(key, all))
}

fn unknown(key: &str, all: &[String]) -> ApiError {
    let near = near_matches(key, all);
    let msg = if near.is_empty() {
        format!("unknown key {key}")
    } else {
        format!("unknown key {key}; did you mean {}?", near.join(", "))
    };
    ApiError::unprocessable(msg).with_details(serde_json::json!({ "key": key, "near": near }))
}

/// Applies `sets` (keys relative to the section `name`, i.e. with the section's own segment) to
/// the section's JSON value. `all` lists every key for the near-match message.
pub fn apply_to_section(v: &mut Value, name: &str, sets: &[&Set], all: &[String]) -> ApiResult<()> {
    for (key, value) in sets {
        let (_, rest) = head(key);
        if rest.is_empty() {
            return Err(ApiError::unprocessable(format!(
                "--set {key}: name a field of the {name} section"
            )));
        }
        let slot = locate(v, rest, name == "strategies").ok_or_else(|| unknown(key, all))?;
        if slot.is_object() && !value.is_object() {
            return Err(ApiError::unprocessable(format!(
                "--set {key}: names a whole table; name one field"
            )));
        }
        *slot = value.clone();
    }
    Ok(())
}

fn locate<'a>(v: &'a mut Value, path: &str, strategies: bool) -> Option<&'a mut Value> {
    let segs: Vec<&str> = path.split('.').collect();
    let mut cur = v;
    for (depth, seg) in segs.iter().copied().enumerate() {
        // The strategies shortcut: `<id>` at the top of the section names the playbook's entry, and
        // a field the entry lacks is one of its params.
        let step = match &*cur {
            Value::Object(m) if m.contains_key(seg) => 0,
            Value::Object(_) if strategies && depth == 0 => 1,
            Value::Object(_) if strategies && depth == 1 => 2,
            Value::Array(_) => 3,
            _ => return None,
        };
        let by_id = |e: &Value| e.get("id").and_then(Value::as_str) == Some(seg);
        cur = match (step, cur) {
            (0, Value::Object(m)) => m.get_mut(seg)?,
            (1, Value::Object(m)) => m
                .get_mut("strategies")?
                .as_array_mut()?
                .iter_mut()
                .find(|e| by_id(e))?,
            (2, Value::Object(m)) => m.get_mut("params")?.as_object_mut()?.get_mut(seg)?,
            (_, Value::Array(a)) => {
                let i = a.iter().position(by_id).or_else(|| seg.parse::<usize>().ok())?;
                a.get_mut(i)?
            }
            _ => return None,
        };
    }
    (!segs.is_empty()).then_some(cur)
}

/// The value at a settable key in a serialised run configuration (`null` if absent).
pub fn default_of(root: &Value, key: &str) -> Value {
    let (h, rest) = head(key);
    let Some(mut v) = root.get(h).cloned() else {
        return Value::Null;
    };
    if rest.is_empty() {
        return v;
    }
    locate(&mut v, rest, h == "strategies")
        .cloned()
        .unwrap_or(Value::Null)
}

/// Every settable key of `cfg`, for the near-match message and the console's key list: leaf paths
/// of each section (playbooks as `strategies.<id>.enabled` and `strategies.<id>.params.<name>`)
/// and the top-level fields.
pub fn settable_keys(cfg: &RunConfig) -> Vec<String> {
    let mut out: Vec<String> = TOP_LEVEL.iter().map(|s| (*s).to_owned()).collect();
    let Ok(Value::Object(root)) = serde_json::to_value(cfg) else {
        return out;
    };
    for s in SECTIONS {
        let Some(v) = root.get(s) else { continue };
        if s == "strategies"
            && let Value::Object(m) = v
        {
            for (k, x) in m {
                if k == "strategies" {
                    for e in x.as_array().into_iter().flatten() {
                        let id = e.get("id").and_then(Value::as_str).unwrap_or("?");
                        leaves(e, &format!("strategies.{id}"), &mut out, &["id"]);
                    }
                } else {
                    leaves(x, &format!("strategies.{k}"), &mut out, &[]);
                }
            }
            continue;
        }
        leaves(v, s, &mut out, &[]);
    }
    out
}

fn leaves(v: &Value, prefix: &str, out: &mut Vec<String>, skip: &[&str]) {
    match v {
        Value::Object(m) if !m.is_empty() => {
            for (k, x) in m {
                if !skip.contains(&k.as_str()) {
                    leaves(x, &format!("{prefix}.{k}"), out, &[]);
                }
            }
        }
        // An array of objects with ids (the buckets): the whole array, and each element's fields by id.
        Value::Array(a) if !a.is_empty() && a.iter().all(|e| e.get("id").is_some_and(Value::is_string)) => {
            out.push(prefix.to_owned());
            for e in a {
                let id = e.get("id").and_then(Value::as_str).unwrap_or("?");
                leaves(e, &format!("{prefix}.{id}"), out, &["id"]);
            }
        }
        _ => out.push(prefix.to_owned()),
    }
}

fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(ca != *cb))
                .min(prev[j + 1] + 1)
                .min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Up to five existing keys nearest to `key`: those sharing its last segment first, then by edit
/// distance (at most a third of the key's length).
pub fn near_matches(key: &str, all: &[String]) -> Vec<String> {
    let last = key.rsplit('.').next().unwrap_or(key);
    let limit = (key.len() / 3).max(2);
    let mut scored: Vec<(usize, &String)> = all
        .iter()
        .filter_map(|k| {
            let d = levenshtein(key, k);
            let k_last = k.rsplit('.').next().unwrap_or(k);
            let tail = levenshtein(last, k_last);
            if k_last == last {
                Some((0, k))
            } else if d <= limit {
                Some((d, k))
            } else if tail <= (last.len() / 3).max(1) {
                Some((limit + tail, k))
            } else {
                None
            }
        })
        .collect();
    scored.sort();
    scored.into_iter().take(5).map(|(_, k)| k.clone()).collect()
}

/// Why two seed lists' configurations cannot be compared seed by seed, or `None` when they can:
/// the same seeds, sessions, first day, burn-in and market section on both sides.
pub fn pairing_problem(a: &[RunConfig], b: &[RunConfig]) -> Option<String> {
    let seeds = |c: &[RunConfig]| {
        let mut s: Vec<u64> = c.iter().map(|x| x.seed).collect();
        s.sort_unstable();
        s
    };
    if seeds(a) != seeds(b) {
        return Some(format!("different seeds ({:?} and {:?})", seeds(a), seeds(b)));
    }
    let (Some(x), Some(y)) = (a.first(), b.first()) else {
        return Some("a report has no stored runs".into());
    };
    if x.sessions != y.sessions {
        return Some(format!("different sessions ({} and {})", x.sessions, y.sessions));
    }
    if x.start_day != y.start_day {
        return Some(format!(
            "different first days ({} and {})",
            x.start_day, y.start_day
        ));
    }
    if x.burn_in_sessions != y.burn_in_sessions {
        return Some(format!(
            "different burn-in ({} and {})",
            x.burn_in_sessions, y.burn_in_sessions
        ));
    }
    if serde_json::to_value(&x.market).ok() != serde_json::to_value(&y.market).ok() {
        return Some("different market settings".into());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn values_and_sweeps_parse() {
        assert_eq!(parse_value("true"), json!(true));
        assert_eq!(parse_value("0.5"), json!(0.5));
        assert_eq!(parse_value("2025-03-03"), json!("2025-03-03"));
        assert_eq!(parse_set("policy.kelly_enabled=false").unwrap().1, json!(false));
        assert!(parse_set("nokey").is_err());
        let (k, v) = parse_sweep("market.universe_size=8,12,[1,2]").unwrap();
        assert_eq!(k, "market.universe_size");
        assert_eq!(v, vec![json!(8), json!(12), json!([1, 2])]);
    }

    #[test]
    fn grid_is_the_product() {
        let g = grid(&[
            ("a".into(), vec![json!(1), json!(2)]),
            ("b".into(), vec![json!(3), json!(4), json!(5)]),
        ])
        .unwrap();
        assert_eq!(g.len(), 6);
        assert_eq!(g[0], vec![("a".into(), json!(1)), ("b".into(), json!(3))]);
        assert_eq!(g[5], vec![("a".into(), json!(2)), ("b".into(), json!(5))]);
        assert_eq!(grid(&[]).unwrap(), vec![Vec::<Set>::new()]);
        let big: Vec<(String, Vec<Value>)> = (0..7)
            .map(|i| (format!("k{i}"), vec![json!(0), json!(1)]))
            .collect();
        assert!(grid(&big).is_err(), "128 points is over the limit");
    }

    #[test]
    fn arrays_with_ids_have_settable_fields() {
        let mut out = Vec::new();
        let v = json!({"buckets": [{"id": "open", "weight_num": 5}, {"id": "midday", "weight_num": 2}], "xs": [1, 2]});
        leaves(&v, "policy", &mut out, &[]);
        for k in [
            "policy.buckets",
            "policy.buckets.open.weight_num",
            "policy.buckets.midday.weight_num",
            "policy.xs",
        ] {
            assert!(out.iter().any(|x| x == k), "{k} missing from {out:?}");
        }
        assert!(!out.iter().any(|x| x == "policy.buckets.open.id"));
    }

    #[test]
    fn locate_follows_ids_and_params() {
        let mut v = json!({"min_rr": 1.2, "strategies": [{"id": "orb_long", "enabled": true, "params": {"min_rvol": 1.5}}]});
        let s1: Set = ("strategies.orb_long.enabled".into(), json!(false));
        let s2: Set = ("strategies.orb_long.min_rvol".into(), json!(2.0));
        let s3: Set = ("strategies.orb_long.params.min_rvol".into(), json!(2.5));
        let s4: Set = ("strategies.min_rr".into(), json!(1.5));
        apply_to_section(&mut v, "strategies", &[&s1, &s2, &s4], &[]).unwrap();
        assert_eq!(v["strategies"][0]["enabled"], json!(false));
        assert_eq!(v["strategies"][0]["params"]["min_rvol"], json!(2.0));
        apply_to_section(&mut v, "strategies", &[&s3], &[]).unwrap();
        assert_eq!(v["strategies"][0]["params"]["min_rvol"], json!(2.5));
        assert_eq!(v["min_rr"], json!(1.5));
        let bad: Set = ("strategies.orb_long.min_rvoll".into(), json!(1));
        assert!(apply_to_section(&mut v, "strategies", &[&bad], &[]).is_err());
    }

    #[test]
    fn near_matches_rank_the_last_segment_first() {
        let all: Vec<String> = [
            "policy.risk_per_trade",
            "policy.kelly_enabled",
            "market.universe_size",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        assert_eq!(
            near_matches("policy.risk_per_trad", &all),
            vec!["policy.risk_per_trade"]
        );
        assert_eq!(
            near_matches("risk.risk_per_trade", &all)[0],
            "policy.risk_per_trade"
        );
        assert_eq!(near_matches("zzz.qqq", &all), Vec::<String>::new());
    }
}
