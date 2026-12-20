//! The generated parts of the example pages (`artha case doc`, docs/plan/wp-46-case-library.md §5).
//!
//! `docs/examples/catalogue.md` is generated whole. Each `docs/examples/<group>.md` keeps whatever
//! prose it has; only the text between `<!-- case:<id> begin -->` and `<!-- case:<id> end -->`
//! is rewritten (a case without a block gets one appended). A scripted path is drawn as an SVG in
//! `docs/assets/cases/<id>.svg`. The numbers are always the run's own.

use super::catalogue::Excuse;
use super::file::{CaseEntry, Level};
use super::matcher::{ExpectResult, lookup};
use super::runner::Executed;
use super::steps::{check_tables, fmt_val, steps};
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

fn keys_text(m: &BTreeMap<String, Value>) -> String {
    m.iter()
        .map(|(k, v)| format!("`{k}` = {}", fmt_val(v)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn table(results: &[ExpectResult]) -> String {
    let mut s = String::from("| Kind | Expected | Observed | Result | Rule |\n|---|---|---|---|---|\n");
    for r in results {
        let mut obs = match &r.observed {
            Value::Object(m) => keys_text(&m.clone().into_iter().collect()),
            other => fmt_val(other),
        };
        let mut exp = keys_text(&r.expected);
        // The default count is "at least one row"; any other count is shown with the rows matched.
        if r.count != serde_json::json!({"min": 1}) || r.expected.is_empty() {
            let sep = |t: &str| if t.is_empty() { "" } else { ", " };
            exp = format!("{exp}{}rows: {}", sep(&exp), fmt_val(&r.count));
            obs = format!("{obs}{}rows: {}", sep(&obs), r.matched);
        }
        let _ = writeln!(
            s,
            "| {}{} | {} | {} | {} | {} |",
            r.kind,
            if r.run == "main" {
                String::new()
            } else {
                format!(" ({})", r.run)
            },
            exp.replace('|', "\\|"),
            obs.replace('|', "\\|"),
            if r.passed { "pass" } else { "**fail**" },
            r.note.replace('|', "\\|").replace('\n', " ")
        );
    }
    s
}

/// `[control]` flattened to dotted keys and formatted values.
fn flatten(v: &Value, prefix: &str, out: &mut Vec<String>) {
    match v {
        Value::Object(m) if !m.is_empty() => {
            for (k, x) in m {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten(x, &key, out);
            }
        }
        // `set.<dotted key>` is shown as the dotted key, as `--set` takes it.
        other => out.push(format!(
            "`{}` = {}",
            prefix.strip_prefix("set.").unwrap_or(prefix),
            fmt_val(other).replace('|', "\\|")
        )),
    }
}

/// The commands that reproduce a case and print the rows behind its expectations.
fn commands(entry: &CaseEntry) -> String {
    let c = &entry.case;
    if c.level != Level::Run {
        return format!(
            "```bash\nartha case run {}    # runs the unit function and prints its worked numbers\n```\n",
            c.id
        );
    }
    let first = c.expect.iter().find(|e| e.run.is_none() && e.kind != "unit");
    let mut s = format!(
        "```bash\nartha case run {id}    # the expectations, pass or fail, and the output hash\n",
        id = c.id
    );
    if let Some(e) = first {
        let sym = e
            .fields
            .get("symbol")
            .and_then(Value::as_u64)
            .map_or_else(String::new, |n| format!(" --symbol {n}"));
        let _ = writeln!(
            s,
            "artha case run {} --dump {}{sym}    # the rows behind them, as JSON lines",
            c.id, e.kind
        );
    }
    let _ = writeln!(
        s,
        "artha case run {} --keep    # store the run so the console can open it\n```\n",
        c.id
    );
    s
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
    // The heading is the id alone, so its anchor is stable (`#fillstop_gap`) and the catalogue can
    // link to it; the title follows as the block's first line.
    let _ = writeln!(s, "### `{}`\n\n**{}**\n", c.id, c.title.trim());
    let _ = writeln!(
        s,
        "**Shows:** [{}]({}) · **Level:** {} · **Case file:** `cases/{}/{}.toml`\n",
        c.shows,
        link(&c.shows),
        if c.level == Level::Run { "run" } else { "unit" },
        c.group(),
        c.id.split_once('.').map_or(c.id.as_str(), |p| p.1),
    );
    if let Some(w) = &c.why_unit {
        let _ = writeln!(s, "**Why a unit case:** {w}\n");
    }
    if !c.explain.setup.trim().is_empty() {
        let _ = writeln!(s, "**Setup:** {}\n", c.explain.setup.trim());
    }
    if path_of(entry).is_some() {
        let _ = writeln!(
            s,
            "![Scripted path of {}: price against minute of session, fills in red](../assets/cases/{}.svg)\n",
            c.id, c.id
        );
    }
    s.push_str(&commands(entry));
    if let Some(main) = ex.runs.get("main") {
        let symbols = symbols_of(entry);
        let st = steps(main, &symbols);
        let lines = st.lines();
        if !lines.is_empty() {
            let _ = writeln!(s, "**What happens** (main run):\n");
            for l in lines.iter().take(MAX_STEPS) {
                let _ = writeln!(s, "- {l}");
            }
            if lines.len() > MAX_STEPS {
                let _ = writeln!(
                    s,
                    "- … and {} more steps of the same kind (`--dump` prints every row).",
                    lines.len() - MAX_STEPS
                );
            }
            s.push('\n');
        }
        s.push_str(&check_tables(main, &symbols));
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
    if let Some(ctl) = &c.control {
        let mut keys = Vec::new();
        flatten(ctl, "", &mut keys);
        let _ = writeln!(
            s,
            "**Try changing:** the control run is this case with {} (its `[control]` table). The rows marked (control) above are its results; `artha case run {} --dump <kind> --control` prints its rows.\n",
            keys.join(", "),
            c.id
        );
    }
    let _ = writeln!(s, "{}", end(&c.id));
    s
}

/// Steps printed per case; the rest are counted.
const MAX_STEPS: usize = 40;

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
