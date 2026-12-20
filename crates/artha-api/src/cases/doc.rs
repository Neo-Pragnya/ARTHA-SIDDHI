//! The generated parts of the example pages (`artha case doc`, docs/plan/wp-46-case-library.md §5).
//!
//! `docs/examples/catalogue.md` is generated whole. Each `docs/examples/<group>.md` keeps whatever
//! prose it has; only the text between `<!-- case:<id> begin -->` and `<!-- case:<id> end -->`
//! is rewritten (a case without a block gets one appended). A scripted path is drawn as an SVG in
//! `docs/assets/cases/<id>.svg`. The numbers are always the run's own.

use super::catalogue::Excuse;
use super::file::{CaseEntry, Level};
use super::matcher::{ExpectResult, lookup};
use super::rows::{Row, RunRecord};
use super::runner::Executed;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// One file `case doc` writes, with its full new text.
#[derive(Debug, Clone, PartialEq)]
pub struct DocFile {
    /// Path relative to the repository root.
    pub path: String,
    /// Full text.
    pub text: String,
}

fn begin(id: &str) -> String {
    format!("<!-- case:{id} begin -->")
}

fn end(id: &str) -> String {
    format!("<!-- case:{id} end -->")
}

/// The docs link of `shows` as seen from `docs/examples/`.
fn link(shows: &str) -> String {
    shows
        .strip_prefix("docs/")
        .map_or_else(|| shows.to_owned(), |s| format!("../{s}"))
}

fn fmt_val(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_f64().map_or_else(
            || n.to_string(),
            |x| {
                if x.fract() == 0.0 && x.abs() < 1e15 {
                    format!("{x:.0}")
                } else {
                    let t = format!("{x:.4}");
                    let t = t.trim_end_matches('0').trim_end_matches('.');
                    if t == "-0" { "0".to_owned() } else { t.to_owned() }
                }
            },
        ),
        Value::Null => "–".into(),
        other => other.to_string(),
    }
}

fn keys_text(m: &BTreeMap<String, Value>) -> String {
    m.iter()
        .map(|(k, v)| format!("`{k}` = {}", fmt_val(v)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn table(results: &[ExpectResult]) -> String {
    let mut s = String::from("| Kind | Expected | Observed | Result | Rule |\n|---|---|---|---|---|\n");
    for r in results {
        let obs = match &r.observed {
            Value::Object(m) => m
                .iter()
                .map(|(k, v)| format!("`{k}` = {}", fmt_val(v)))
                .collect::<Vec<_>>()
                .join(", "),
            other => fmt_val(other),
        };
        let _ = writeln!(
            s,
            "| {}{} | {} | {} | {} | {} |",
            r.kind,
            if r.run == "main" {
                String::new()
            } else {
                format!(" ({})", r.run)
            },
            keys_text(&r.expected).replace('|', "\\|"),
            obs.replace('|', "\\|"),
            if r.passed { "pass" } else { "**fail**" },
            r.note.replace('|', "\\|").replace('\n', " ")
        );
    }
    s
}

fn num(r: &Row, k: &str) -> String {
    lookup(r, k).map_or_else(|| "–".into(), fmt_val)
}

/// A step-by-step account of what happened on the symbols the expectations name.
pub fn steps(rec: &RunRecord, symbols: &BTreeSet<u64>) -> Vec<String> {
    let on = |r: &Row| {
        symbols.is_empty()
            || lookup(r, "symbol")
                .and_then(Value::as_u64)
                .is_some_and(|s| symbols.contains(&s))
    };
    let mut lines: Vec<(i64, String)> = Vec::new();
    let mut push = |r: &Row, text: String| {
        let ts = lookup(r, "ts").and_then(Value::as_i64).unwrap_or(0);
        let when = format!("day {} {}", num(r, "day_offset"), num(r, "time"));
        lines.push((ts, format!("{when} — {text}")));
    };
    for r in rec.rows("plan").unwrap_or_default().iter().filter(|r| on(r)) {
        push(
            r,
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
            ),
        );
    }
    for r in rec
        .rows("allocation")
        .unwrap_or_default()
        .iter()
        .filter(|r| on(r))
    {
        push(
            r,
            format!(
                "allocation for plan {}: qty {} (risk {}, cash {}, position cap {}, liquidity {}, bucket {}; Kelly scale {}), binding {}",
                num(r, "plan"),
                num(r, "qty"),
                num(r, "qty_by_risk"),
                num(r, "qty_by_cash"),
                num(r, "qty_by_position_cap"),
                num(r, "qty_by_liquidity"),
                num(r, "qty_by_bucket"),
                num(r, "kelly_scale"),
                num(r, "binding"),
            ),
        );
    }
    for r in rec.rows("decision").unwrap_or_default().iter().filter(|r| on(r)) {
        let failed: Vec<String> = lookup(r, "failed")
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(|c| {
                        format!(
                            "{c} (value {}, limit {})",
                            num(r, &format!("check.{c}.value")),
                            num(r, &format!("check.{c}.limit"))
                        )
                    })
                    .collect()
            });
        let verdict = if failed.is_empty() {
            "approved".to_owned()
        } else {
            format!("rejected: {}", failed.join(", "))
        };
        push(r, format!("risk gate ({}): {verdict}", num(r, "subject_kind")));
    }
    for r in rec.rows("order").unwrap_or_default().iter().filter(|r| on(r)) {
        push(
            r,
            format!(
                "order {} {} {} {} × {} → {}{}",
                num(r, "id"),
                num(r, "role"),
                num(r, "side"),
                num(r, "kind"),
                num(r, "qty"),
                num(r, "status"),
                lookup(r, "reason")
                    .filter(|v| !v.is_null())
                    .map_or_else(String::new, |v| format!(" ({})", fmt_val(v)))
            ),
        );
    }
    for r in rec.rows("fill").unwrap_or_default().iter().filter(|r| on(r)) {
        push(
            r,
            format!(
                "fill of order {} ({}): {} × {} at {} (reference {}, slippage {} bp, fees {})",
                num(r, "order"),
                num(r, "role"),
                num(r, "side"),
                num(r, "qty"),
                num(r, "px"),
                num(r, "ref_px"),
                num(r, "slippage_bps"),
                num(r, "fees"),
            ),
        );
    }
    for r in rec.rows("trade").unwrap_or_default().iter().filter(|r| on(r)) {
        push(
            r,
            format!(
                "trade closed by {}: {} shares, entry {}, exit {}, net {}, R {}",
                num(r, "exit"),
                num(r, "qty"),
                num(r, "entry_px"),
                num(r, "exit_px"),
                num(r, "net"),
                num(r, "r"),
            ),
        );
    }
    lines.sort_by_key(|(ts, _)| *ts);
    lines.into_iter().map(|(_, s)| s).take(60).collect()
}

/// The symbols an entry's expectations and scripts name.
fn symbols_of(entry: &CaseEntry) -> BTreeSet<u64> {
    let mut out: BTreeSet<u64> = entry
        .case
        .expect
        .iter()
        .filter_map(|e| e.fields.get("symbol").and_then(Value::as_u64))
        .collect();
    if let Some(Value::Array(scripts)) = entry
        .case
        .run
        .as_ref()
        .and_then(|r| r.market.as_ref())
        .and_then(|m| m.get("scripts"))
    {
        out.extend(
            scripts
                .iter()
                .filter_map(|s| s.get("symbol").and_then(Value::as_u64)),
        );
    }
    out
}

/// The waypoints of the first `path` script, if any.
fn path_of(entry: &CaseEntry) -> Option<Vec<(f64, f64)>> {
    let scripts = entry
        .case
        .run
        .as_ref()?
        .market
        .as_ref()?
        .get("scripts")?
        .as_array()?;
    let p = scripts
        .iter()
        .find(|s| s.get("type").and_then(Value::as_str) == Some("path"))?;
    p.get("waypoints")?
        .as_array()?
        .iter()
        .map(|w| Some((w.get(0)?.as_f64()?, w.get(1)?.as_f64()?)))
        .collect()
}

/// A small SVG of a scripted path (price against minute of session) with the fills marked.
#[allow(clippy::many_single_char_names)]
pub fn path_svg(points: &[(f64, f64)], fills: &[(f64, f64)]) -> String {
    let (w, h, pad) = (480.0, 160.0, 24.0);
    let lo = points
        .iter()
        .chain(fills)
        .map(|p| p.1)
        .fold(f64::INFINITY, f64::min);
    let hi = points
        .iter()
        .chain(fills)
        .map(|p| p.1)
        .fold(f64::NEG_INFINITY, f64::max);
    let span = (hi - lo).max(0.01);
    let x = |m: f64| pad + (w - 2.0 * pad) * m / 390.0;
    let y = |p: f64| h - pad - (h - 2.0 * pad) * (p - lo) / span;
    let mut pts: Vec<(f64, f64)> = points.to_vec();
    if let Some(&(m, p)) = pts.last()
        && m < 390.0
    {
        pts.push((390.0, p));
    }
    let line: Vec<String> = pts
        .iter()
        .map(|&(m, p)| format!("{:.1},{:.1}", x(m), y(p)))
        .collect();
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\" role=\"img\" aria-label=\"Scripted price path\">\n\
         <rect width=\"{w}\" height=\"{h}\" fill=\"none\" stroke=\"#8884\"/>\n\
         <polyline fill=\"none\" stroke=\"#2a6fdb\" stroke-width=\"2\" points=\"{}\"/>\n",
        line.join(" ")
    );
    for &(m, p) in fills {
        let _ = writeln!(
            s,
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4\" fill=\"#d9534f\"/>",
            x(m),
            y(p)
        );
    }
    let _ = writeln!(
        s,
        "<text x=\"{pad}\" y=\"14\" font-size=\"11\" fill=\"#888\">{hi:.2}</text>\n<text x=\"{pad}\" y=\"{:.0}\" font-size=\"11\" fill=\"#888\">{lo:.2}</text>\n<text x=\"{:.0}\" y=\"{:.0}\" font-size=\"11\" fill=\"#888\">minute of session (fills in red)</text>\n</svg>",
        h - 6.0,
        w - 200.0,
        h - 6.0
    );
    s
}

/// The generated block of one case.
pub fn block(entry: &CaseEntry, ex: &Executed) -> String {
    let c = &entry.case;
    let mut s = String::new();
    let _ = writeln!(s, "{}", begin(&c.id));
    let _ = writeln!(s, "### `{}` — {}\n", c.id, c.title);
    let _ = writeln!(
        s,
        "**Shows:** [{}]({}) · **Level:** {}\n",
        c.shows,
        link(&c.shows),
        if c.level == Level::Run { "run" } else { "unit" }
    );
    if let Some(w) = &c.why_unit {
        let _ = writeln!(s, "**Why a unit case:** {w}\n");
    }
    if !c.explain.setup.trim().is_empty() {
        let _ = writeln!(s, "**Setup:** {}\n", c.explain.setup.trim());
    }
    if path_of(entry).is_some() {
        let _ = writeln!(s, "![Scripted path of {}](../assets/cases/{}.svg)\n", c.id, c.id);
    }
    let _ = writeln!(s, "```bash\nartha case run {}\n```\n", c.id);
    if let Some(main) = ex.runs.get("main") {
        let steps = steps(main, &symbols_of(entry));
        if !steps.is_empty() {
            let _ = writeln!(s, "**What happens:**\n");
            for l in steps {
                let _ = writeln!(s, "- {l}");
            }
            s.push('\n');
        }
    }
    if let Some(w) = &ex.worked {
        let _ = writeln!(
            s,
            "**Worked numbers:**\n\n```json\n{}\n```\n",
            serde_json::to_string_pretty(w).unwrap_or_default()
        );
    }
    let _ = writeln!(s, "**Expectations:**\n\n{}", table(&ex.expectations));
    if !c.explain.text.trim().is_empty() {
        let _ = writeln!(s, "**Why:** {}\n", c.explain.text.trim());
    }
    let _ = writeln!(s, "{}", end(&c.id));
    s
}

/// Rewrites the blocks of `ids` inside `page`, appending blocks that are missing.
pub fn splice(page: &str, blocks: &[(String, String)]) -> String {
    let mut out = page.to_owned();
    for (id, text) in blocks {
        let (b, e) = (begin(id), end(id));
        match (out.find(&b), out.find(&e)) {
            (Some(i), Some(j)) if j > i => {
                let j = j + e.len();
                let tail = out[j..].strip_prefix('\n').unwrap_or(&out[j..]).to_owned();
                out = format!("{}{}{}", &out[..i], text, tail);
            }
            _ => {
                if !out.ends_with("\n\n") && !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(text);
                out.push('\n');
            }
        }
    }
    out
}

/// The catalogue page.
pub fn catalogue(entries: &[CaseEntry], passed: &BTreeMap<String, bool>, excuses: &[Excuse]) -> String {
    let mut s = String::from(
        "# Case catalogue\n\n<!-- generated by `artha case doc`; do not edit by hand -->\n\n\
         Every case of the library, by group: its id, the rule it shows, its level and whether it passed when the page was generated. Results are on a synthetic market.\n",
    );
    let mut groups: BTreeMap<&str, Vec<&CaseEntry>> = BTreeMap::new();
    for e in entries {
        groups.entry(e.case.group()).or_default().push(e);
    }
    for (g, es) in groups {
        let _ = writeln!(
            s,
            "\n## {g} ({})\n\n| Case | Title | Rule | Level | State |\n|---|---|---|---|---|",
            es.len()
        );
        for e in es {
            let c = &e.case;
            let anchor = c.id.replace('.', "");
            let _ = writeln!(
                s,
                "| [`{}`]({g}.md#{}) | {} | [{}]({}) | {} | {} |",
                c.id,
                anchor,
                c.title.replace('|', "\\|"),
                c.shows.rsplit('/').next().unwrap_or(&c.shows),
                link(&c.shows),
                if c.level == Level::Run { "run" } else { "unit" },
                match passed.get(&c.id) {
                    Some(true) => "pass",
                    Some(false) => "**fail**",
                    None => "not run",
                }
            );
        }
    }
    if !excuses.is_empty() {
        let _ = writeln!(
            s,
            "\n## Members without a case ({})\n\nCatalogue members no case could be constructed for, with the reason (`cases/uncovered.toml`). Enum members can never be listed here.\n\n| Member | Reason |\n|---|---|",
            excuses.len()
        );
        for e in excuses {
            let _ = writeln!(s, "| `{}` | {} |", e.member, e.reason.replace('|', "\\|"));
        }
    }
    s
}

/// Every file `case doc` writes, given each case's execution. `pages` holds the current text of
/// existing group pages (`docs/examples/<group>.md`).
pub fn files(
    entries: &[CaseEntry],
    executed: &BTreeMap<String, (Executed, bool)>,
    pages: &BTreeMap<String, String>,
    excuses: &[Excuse],
) -> Vec<DocFile> {
    let passed: BTreeMap<String, bool> = executed.iter().map(|(k, v)| (k.clone(), v.1)).collect();
    let mut out = vec![DocFile {
        path: "docs/examples/catalogue.md".into(),
        text: catalogue(entries, &passed, excuses),
    }];
    let mut groups: BTreeMap<&str, Vec<(String, String)>> = BTreeMap::new();
    for e in entries {
        let Some((ex, _)) = executed.get(&e.case.id) else {
            continue;
        };
        groups
            .entry(e.case.group())
            .or_default()
            .push((e.case.id.clone(), block(e, ex)));
        if let Some(points) = path_of(e) {
            let fills: Vec<(f64, f64)> = ex
                .runs
                .get("main")
                .and_then(|r| r.rows("fill"))
                .unwrap_or_default()
                .iter()
                .filter(|r| {
                    symbols_of(e).contains(&lookup(r, "symbol").and_then(Value::as_u64).unwrap_or(u64::MAX))
                })
                .filter(|r| lookup(r, "day_offset").and_then(Value::as_i64) == script_day(e))
                .filter_map(|r| Some((lookup(r, "minute")?.as_f64()?, lookup(r, "px")?.as_f64()?)))
                .collect();
            out.push(DocFile {
                path: format!("docs/assets/cases/{}.svg", e.case.id),
                text: path_svg(&points, &fills),
            });
        }
    }
    for (g, blocks) in groups {
        let path = format!("docs/examples/{g}.md");
        let page = pages.get(&path).cloned().unwrap_or_else(|| {
            format!(
                "# Cases: {g}\n\nResults are on a synthetic market. See the [catalogue](catalogue.md).\n\n"
            )
        });
        out.push(DocFile {
            text: splice(&page, &blocks),
            path,
        });
    }
    out
}

fn script_day(e: &CaseEntry) -> Option<i64> {
    let scripts = e.case.run.as_ref()?.market.as_ref()?.get("scripts")?.as_array()?;
    let p = scripts
        .iter()
        .find(|s| s.get("type").and_then(Value::as_str) == Some("path"))?;
    p.get("day_offset")?.as_i64()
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
    }

    #[test]
    fn splice_rewrites_only_the_block() {
        let page = "# T\n\nprose\n\n<!-- case:a.b begin -->\nold\n<!-- case:a.b end -->\n\nmore prose\n";
        let new = splice(
            page,
            &[(
                "a.b".into(),
                "<!-- case:a.b begin -->\nnew\n<!-- case:a.b end -->\n".into(),
            )],
        );
        assert_eq!(
            new,
            "# T\n\nprose\n\n<!-- case:a.b begin -->\nnew\n<!-- case:a.b end -->\n\nmore prose\n"
        );
        let added = splice("# T\n", &[("c.d".into(), "X\n".into())]);
        assert!(added.ends_with("X\n\n") || added.ends_with("X\n"));
        assert!(path_svg(&[(0.0, 10.0), (100.0, 11.0)], &[(50.0, 10.5)]).contains("<circle"));
    }
}
