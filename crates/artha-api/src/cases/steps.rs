//! The "what happens" account of a case run on its example page (`artha case doc`).
//!
//! Every line is built from the run's own rows: plans, allocations with their bounds, abstentions
//! with the condition that failed, risk decisions, orders with their status path, fills with the
//! bar they filled on, ledger entries and trades. Lines are ordered by event time; rows of the
//! same time keep the order of the pipeline (plan, sizing, gate, order, fill, ledger, trade).

use super::matcher::lookup;
use super::rows::{Row, RunRecord};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// Formats a value for a page: numbers to at most four decimals without a trailing point or a
/// negative zero, strings bare, arrays and objects with their members formatted the same way.
pub fn fmt_val(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_f64().map_or_else(
            || n.to_string(),
            |x| {
                if x == 0.0 {
                    "0".to_owned()
                } else if x.fract() == 0.0 && x.abs() < 1e15 {
                    format!("{x:.0}")
                } else {
                    let t = format!("{x:.4}");
                    let t = t.trim_end_matches('0').trim_end_matches('.');
                    if t == "-0" { "0".to_owned() } else { t.to_owned() }
                }
            },
        ),
        Value::Null => "–".into(),
        Value::Bool(b) => b.to_string(),
        Value::Array(a) => format!("[{}]", a.iter().map(fmt_val).collect::<Vec<_>>().join(", ")),
        Value::Object(m) => format!(
            "{{{}}}",
            m.iter()
                .map(|(k, v)| format!("{k}: {}", fmt_val(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// The formatted value at a dotted path, or `–`.
pub fn num(r: &Row, k: &str) -> String {
    lookup(r, k).map_or_else(|| "–".into(), fmt_val)
}

fn symbol_of(r: &Row) -> Option<u64> {
    lookup(r, "symbol").and_then(Value::as_u64)
}

fn ts_of(r: &Row) -> i64 {
    lookup(r, "ts").and_then(Value::as_i64).unwrap_or(0)
}

/// The steps of a run, in time order, on the symbols an entry names (all symbols when empty).
pub struct Steps {
    lines: Vec<(i64, String)>,
}

impl Steps {
    /// Every line, in time order.
    pub fn lines(&self) -> Vec<&str> {
        self.lines.iter().map(|(_, s)| s.as_str()).collect()
    }
}

fn when(r: &Row) -> String {
    format!("day {} {}", num(r, "day_offset"), num(r, "time"))
}

fn plan_line(r: &Row) -> String {
    format!(
        "plan {} `{}` ({}): entry {} {}, stop {}, target {}, R/share {}, P(target) {} ({}), E[R net, lo] {}; final status {}",
        num(r, "id"),
        num(r, "strategy"),
        if r.get("shadow").and_then(Value::as_bool) == Some(true) {
            "shadow"
        } else {
            "real"
        },
        num(r, "entry_kind"),
        num(r, "ref_px"),
        num(r, "stop_px"),
        num(r, "target_px"),
        num(r, "r_per_share"),
        num(r, "p_target"),
        num(r, "calibration"),
        num(r, "outcome.exp_r_net_lo"),
        num(r, "status"),
    )
}

fn allocation_line(r: &Row) -> String {
    format!(
        "sizing of plan {}: qty {} = the smallest of risk {}, cash {}, position cap {}, liquidity {}, bucket {} (Kelly scale {}); binding bound {}",
        num(r, "plan"),
        num(r, "qty"),
        num(r, "qty_by_risk"),
        num(r, "qty_by_cash"),
        num(r, "qty_by_position_cap"),
        num(r, "qty_by_liquidity"),
        num(r, "qty_by_bucket"),
        num(r, "kelly_scale"),
        num(r, "binding"),
    )
}

fn decision_line(r: &Row) -> String {
    let failed: Vec<String> = lookup(r, "failed")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(|c| {
                    format!(
                        "`{c}` (value {}, limit {})",
                        num(r, &format!("check.{c}.value")),
                        num(r, &format!("check.{c}.limit"))
                    )
                })
                .collect()
        });
    let n = lookup(r, "checks").and_then(Value::as_array).map_or(0, Vec::len);
    let verdict = if failed.is_empty() {
        format!("approved, all {n} checks passed")
    } else {
        format!("rejected by {}", failed.join(", "))
    };
    format!(
        "risk decision {} on a {} subject: {verdict}",
        num(r, "id"),
        num(r, "subject_kind")
    )
}

fn order_line(r: &Row) -> String {
    let px = match lookup(r, "kind").and_then(Value::as_str) {
        Some("limit") => format!(
            " at {}",
            lookup(r, "limit")
                .or_else(|| lookup(r, "px"))
                .map_or_else(|| "–".into(), fmt_val)
        ),
        Some("stop") => format!(" at {}", num(r, "px")),
        Some("stop_limit") => format!(" (stop {}, limit {})", num(r, "stop"), num(r, "limit")),
        _ => String::new(),
    };
    let path = lookup(r, "statuses").and_then(Value::as_array).map_or_else(
        || num(r, "status"),
        |a| a.iter().map(fmt_val).collect::<Vec<_>>().join(" → "),
    );
    format!(
        "order {} ({}) {} {}{} × {}: {}{}",
        num(r, "id"),
        num(r, "role"),
        num(r, "side"),
        num(r, "kind"),
        px,
        num(r, "qty"),
        path,
        lookup(r, "reason")
            .filter(|v| !v.is_null())
            .map_or_else(String::new, |v| format!(" ({})", fmt_val(v)))
    )
}

/// The (symbol, day, minute) of the bar a fill was made on. Bar rows are timed by the minute they
/// start; the kernel evaluates fills at each minute's close, so a fill stamped minute `m` (the step
/// at the close) was made against the bar that started at `m − 1`.
fn fill_bar(r: &Row) -> (u64, i64, i64) {
    (
        symbol_of(r).unwrap_or(u64::MAX),
        lookup(r, "day_offset").and_then(Value::as_i64).unwrap_or(-1),
        lookup(r, "minute")
            .and_then(Value::as_i64)
            .map_or(i64::MIN, |m| m - 1),
    )
}

fn fill_line(r: &Row, bars: &BTreeMap<(u64, i64, i64), Row>) -> String {
    let mut s = format!(
        "fill of order {} ({}): {} × {} at {} (reference {}, slippage {} bp, fees {})",
        num(r, "order"),
        num(r, "role"),
        num(r, "side"),
        num(r, "qty"),
        num(r, "px"),
        num(r, "ref_px"),
        num(r, "slippage_bps"),
        num(r, "fees"),
    );
    if let Some(b) = bars.get(&fill_bar(r)) {
        let _ = write!(
            s,
            "; its bar {}–{}: open {}, high {}, low {}, close {}, volume {}",
            num(b, "time"),
            num(r, "time"),
            num(b, "o"),
            num(b, "h"),
            num(b, "l"),
            num(b, "c"),
            num(b, "v")
        );
    }
    s
}

fn ledger_line(r: &Row) -> String {
    let mut parts = Vec::new();
    for (k, name) in [
        ("d_settled", "settled"),
        ("d_unsettled", "unsettled"),
        ("d_reserved", "reserved"),
    ] {
        if lookup(r, k).and_then(Value::as_f64).is_some_and(|x| x != 0.0) {
            parts.push(format!("{name} {}", num(r, k)));
        }
    }
    let settle = lookup(r, "settles_on")
        .filter(|v| !v.is_null())
        .map_or_else(String::new, |v| format!(", settles on {}", fmt_val(v)));
    format!(
        "ledger `{}`: {}{settle}; balances after: settled {}, unsettled {}, reserved {}",
        num(r, "kind"),
        if parts.is_empty() {
            "no change".to_owned()
        } else {
            parts.join(", ")
        },
        num(r, "after.settled"),
        num(r, "after.unsettled"),
        num(r, "after.reserved"),
    )
}

fn trade_line(r: &Row) -> String {
    format!(
        "trade closed by {}: {} shares, entry {}, exit {}, net {}, R {}",
        num(r, "exit"),
        num(r, "qty"),
        num(r, "entry_px"),
        num(r, "exit_px"),
        num(r, "net"),
        num(r, "r"),
    )
}

/// The names of the conditions an abstention failed (its grouping key on the page).
fn abstention_key(r: &Row) -> String {
    lookup(r, "detail")
        .and_then(Value::as_array)
        .map_or_else(String::new, |d| {
            d.iter()
                .filter_map(|x| {
                    x.get("note")
                        .and_then(Value::as_str)
                        .filter(|n| n.ends_with("fail"))
                        .map(|n| (x, n))
                })
                .map(|(x, n)| format!("{} {n}", x.get("key").map_or_else(String::new, fmt_val)))
                .collect::<Vec<_>>()
                .join("; ")
        })
}

/// The conditions an abstention failed, from its `detail` (or its evidence when it has none).
fn abstention_reason(r: &Row) -> String {
    let detail = lookup(r, "detail").and_then(Value::as_array);
    let failing: Vec<String> = detail.map_or_else(Vec::new, |d| {
        d.iter()
            .filter(|x| {
                x.get("note")
                    .and_then(Value::as_str)
                    .is_some_and(|n| n.ends_with("fail"))
            })
            .map(|x| {
                format!(
                    "{} = {} ({})",
                    x.get("key").map_or_else(String::new, fmt_val),
                    x.get("value").map_or_else(String::new, fmt_val),
                    x.get("note").map_or_else(String::new, fmt_val)
                )
            })
            .collect()
    });
    if !failing.is_empty() {
        return format!("failed: {}", failing.join("; "));
    }
    let ev: Vec<String> = lookup(r, "evidence")
        .and_then(Value::as_object)
        .map_or_else(Vec::new, |m| {
            m.iter()
                .take(2)
                .map(|(k, x)| format!("{k}: {}", x.get("note").map_or_else(|| fmt_val(x), fmt_val)))
                .collect()
        });
    if ev.is_empty() {
        String::new()
    } else {
        format!("evidence {}", ev.join("; "))
    }
}

/// (code, playbook, symbol, failing conditions): abstentions with the same key share one line.
type AbstentionKey = (String, String, String, String);

/// Builds the steps of `rec` on `symbols`.
pub fn steps(rec: &RunRecord, symbols: &BTreeSet<u64>) -> Steps {
    let on = |r: &Row| symbols.is_empty() || symbol_of(r).is_some_and(|s| symbols.contains(&s));
    let rows = |k: &str| rec.rows(k).unwrap_or_default();
    let mut lines: Vec<(i64, String)> = Vec::new();
    let mut push = |r: &Row, text: String| lines.push((ts_of(r), format!("{} — {text}", when(r))));

    for r in rows("plan").iter().filter(|r| on(r)) {
        push(r, plan_line(r));
    }
    for r in rows("allocation").iter().filter(|r| on(r)) {
        push(r, allocation_line(r));
    }
    // Abstentions repeat at every scan: one line per (code, playbook, symbol, reason).
    let mut abst: BTreeMap<AbstentionKey, (Row, usize, String)> = BTreeMap::new();
    for r in rows("abstention").iter().filter(|r| on(r)) {
        let key = (
            num(r, "code"),
            num(r, "strategy"),
            num(r, "symbol"),
            abstention_key(r),
        );
        abst.entry(key)
            .and_modify(|e| {
                e.1 += 1;
                e.2 = when(r);
            })
            .or_insert_with(|| (r.clone(), 1, when(r)));
    }
    for ((code, strategy, symbol, _), (r, n, last)) in abst {
        let again = if n > 1 {
            format!("; {n} times, the last at {last}")
        } else {
            String::new()
        };
        let reason = abstention_reason(&r);
        let reason = if reason.is_empty() {
            String::new()
        } else {
            format!(" — {reason}")
        };
        push(
            &r,
            format!("abstention `{code}` of `{strategy}` on symbol {symbol}{reason}{again}"),
        );
    }
    for r in rows("decision").iter().filter(|r| on(r)) {
        push(r, decision_line(r));
    }
    for r in rows("order").iter().filter(|r| on(r)) {
        push(r, order_line(r));
    }
    let fills: Vec<Row> = rows("fill").into_iter().filter(|r| on(r)).collect();
    let bars: BTreeMap<(u64, i64, i64), Row> = if fills.is_empty() {
        BTreeMap::new()
    } else {
        let wanted: BTreeSet<(u64, i64, i64)> = fills.iter().map(fill_bar).collect();
        rows("bar")
            .into_iter()
            .filter_map(|b| {
                let k = (
                    symbol_of(&b)?,
                    lookup(&b, "day_offset")?.as_i64()?,
                    lookup(&b, "minute")?.as_i64()?,
                );
                wanted.contains(&k).then_some((k, b))
            })
            .collect()
    };
    for r in &fills {
        push(r, fill_line(r, &bars));
    }
    // Ledger rows of the named symbols; account rows (reserve, settle, …) only when no other
    // symbol traded, so they belong to this case's orders. The opening deposit is left out.
    let orders = rows("order");
    let others_traded = orders.iter().any(|r| !on(r));
    for r in rows("ledger").iter().filter(|r| num(r, "kind") != "deposit") {
        let mine = match symbol_of(r) {
            Some(_) => on(r),
            None => !others_traded,
        };
        if mine {
            push(r, ledger_line(r));
        }
    }
    for r in rows("trade").iter().filter(|r| on(r)) {
        push(r, trade_line(r));
    }
    lines.sort_by_key(|(ts, _)| *ts);
    Steps { lines }
}

/// Tables of every risk check of up to two decisions on the named symbols: the first rejection
/// and the first approval, so a reader sees each check's value against its limit. Plain Markdown
/// (no raw HTML), because the documentation site drops raw HTML.
pub fn check_tables(rec: &RunRecord, symbols: &BTreeSet<u64>) -> String {
    let decisions: Vec<Row> = rec
        .rows("decision")
        .unwrap_or_default()
        .into_iter()
        .filter(|r| symbols.is_empty() || symbol_of(r).is_some_and(|s| symbols.contains(&s)))
        .collect();
    let rejected = |r: &&Row| lookup(r, "approved").and_then(Value::as_bool) == Some(false);
    let picks: Vec<&Row> = decisions
        .iter()
        .find(rejected)
        .into_iter()
        .chain(decisions.iter().find(|r| !rejected(r)))
        .collect();
    let mut s = String::new();
    for r in picks {
        let Some(checks) = lookup(r, "checks").and_then(Value::as_array) else {
            continue;
        };
        let _ = writeln!(
            s,
            "**Every check of risk decision {}** ({}, {}, a {} subject), in the order the gate runs them:\n\n| # | Check | Value | Limit | Result |\n|---|---|---|---|---|",
            num(r, "id"),
            if rejected(&r) { "rejected" } else { "approved" },
            when(r),
            num(r, "subject_kind"),
        );
        for (i, c) in checks.iter().enumerate() {
            let passed = c.get("passed").and_then(Value::as_bool) == Some(true);
            let _ = writeln!(
                s,
                "| {} | `{}` | {} | {} | {} |",
                i + 1,
                c.get("code").map_or_else(String::new, fmt_val),
                c.get("value").map_or_else(String::new, fmt_val),
                c.get("limit").map_or_else(String::new, fmt_val),
                if passed { "pass" } else { "**fail**" }
            );
        }
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_without_a_trailing_point() {
        assert_eq!(fmt_val(&serde_json::json!(5.999_999_99)), "6");
        assert_eq!(fmt_val(&serde_json::json!(-0.000_01)), "0");
        assert_eq!(fmt_val(&serde_json::json!(408.163_265)), "408.1633");
        assert_eq!(fmt_val(&serde_json::json!(50.0)), "50");
        assert_eq!(fmt_val(&serde_json::json!(0.25)), "0.25");
        assert_eq!(fmt_val(&serde_json::json!(-0.0)), "0");
    }

    #[test]
    fn nested_values_are_formatted_member_by_member() {
        assert_eq!(
            fmt_val(&serde_json::json!({"bull": 0.444_702_037, "bear": 0.25})),
            "{bear: 0.25, bull: 0.4447}"
        );
        assert_eq!(fmt_val(&serde_json::json!(["held", "new"])), "[held, new]");
    }
}
