//! `artha case list|run|check|doc|bless` — the case library (docs/11 §10).

use crate::config::Loaded;
use anyhow::{Context, Result, anyhow, bail};
use artha_api::cases::catalogue;
use artha_api::cases::doc;
use artha_api::cases::file::{CaseEntry, CaseFile, load_dir};
use artha_api::cases::matcher::lookup;
use artha_api::cases::runner::{self, CaseResult};
use artha_api::{ServerOptions, StoreHandle};
use clap::Subcommand;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Case subcommands.
#[derive(Debug, Subcommand)]
pub enum CaseCmd {
    /// List the cases (id, level, title).
    List {
        /// Only this group.
        #[arg(long)]
        group: Option<String>,
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Run one case and print each expectation with pass or fail and the observed value.
    Run {
        /// Case id (`fill.stop_gap`) or the path of a case file.
        id: String,
        /// Store the run (and its control run) in the data directory so the console can open it.
        #[arg(long)]
        keep: bool,
        /// Print the rows of this kind (`plan`, `fill`, `decision`, …) as JSON lines.
        #[arg(long)]
        dump: Option<String>,
        /// With `--dump`: only rows of this symbol.
        #[arg(long)]
        symbol: Option<u64>,
        /// With `--dump`: the control run instead of the main run.
        #[arg(long)]
        control: bool,
        /// Print the result as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Run every case (or a group): one line per case, then the totals; non-zero exit on any failure.
    Check {
        /// Only this group.
        #[arg(long)]
        group: Option<String>,
        /// Worker threads (default: cores − 1).
        #[arg(long)]
        workers: Option<usize>,
        /// Skip the catalogue completeness check (it runs by default when no --group is given).
        #[arg(long)]
        no_catalogue: bool,
    },
    /// Regenerate the example pages' generated blocks (docs/examples/, docs/assets/cases/).
    Doc {
        /// Repository root to write under (default: the current directory).
        #[arg(long, default_value = ".")]
        root: PathBuf,
        /// Do not write; fail when a page is stale.
        #[arg(long)]
        check: bool,
    },
    /// Rewrite the stored output hash of cases after a reviewed change.
    Bless {
        /// Case ids (or `--all`).
        ids: Vec<String>,
        /// Every case.
        #[arg(long)]
        all: bool,
    },
}

fn entries(dir: &Path, group: Option<&str>) -> Result<Vec<CaseEntry>> {
    let all = load_dir(dir).map_err(|e| anyhow!("{}", e.message))?;
    Ok(all
        .into_iter()
        .filter(|e| group.is_none_or(|g| e.case.group() == g))
        .collect())
}

fn find(dir: &Path, id: &str) -> Result<CaseEntry> {
    let p = Path::new(id);
    if p.extension().is_some_and(|x| x == "toml") {
        let text = std::fs::read_to_string(p).with_context(|| format!("reading {id}"))?;
        let case = CaseFile::parse(&text).map_err(|e| anyhow!("{}", e.message))?;
        return Ok(CaseEntry {
            case,
            path: p.to_path_buf(),
        });
    }
    entries(dir, None)?
        .into_iter()
        .find(|e| e.case.id == id)
        .ok_or_else(|| anyhow!("no case {id} in {}", dir.display()))
}

fn workers(w: Option<usize>) -> usize {
    w.unwrap_or_else(|| std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1).max(1)))
}

/// Runs a case subcommand.
pub fn run(loaded: &Loaded, data_dir: &Path, cases: &Path, cmd: CaseCmd) -> Result<ExitCode> {
    let defaults = runner::case_defaults(&loaded.defaults);
    match cmd {
        CaseCmd::List { group, json } => {
            let es = entries(cases, group.as_deref())?;
            if json {
                let v: Vec<Value> = es
                    .iter()
                    .map(|e| {
                        serde_json::json!({ "id": e.case.id, "group": e.case.group(), "title": e.case.title,
                            "shows": e.case.shows, "level": e.case.level })
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&v)?);
            } else {
                for e in &es {
                    println!("{:<44} {:<4} {}", e.case.id, level(&e.case), e.case.title);
                }
                println!("{} cases", es.len());
            }
            Ok(ExitCode::SUCCESS)
        }
        CaseCmd::Run {
            id,
            keep,
            dump,
            symbol,
            control,
            json,
        } => {
            let entry = find(cases, &id)?;
            let t0 = std::time::Instant::now();
            let ex = runner::execute(&defaults, &entry.case).map_err(|e| anyhow!("{}", e.message))?;
            if let Some(kind) = dump {
                let mut out = std::io::stdout().lock();
                if let (Some(Value::Array(rows)), "unit") = (&ex.worked, kind.as_str()) {
                    for r in rows {
                        if !emit(&mut out, &serde_json::to_string(r)?)? {
                            break;
                        }
                    }
                    return Ok(ExitCode::SUCCESS);
                }
                let rec = ex
                    .runs
                    .get(if control { "control" } else { "main" })
                    .ok_or_else(|| anyhow!("no such run in this case"))?;
                let rows = rec
                    .rows(&kind)
                    .ok_or_else(|| anyhow!("unknown row kind {kind}"))?;
                for r in rows {
                    if symbol.is_none_or(|s| lookup(&r, "symbol").and_then(Value::as_u64) == Some(s))
                        && !emit(&mut out, &serde_json::to_string(&r)?)?
                    {
                        break;
                    }
                }
                return Ok(ExitCode::SUCCESS);
            }
            let stored = runner::read_hashes(&entry.hash_path());
            let hash_ok = !ex.hashes.is_empty() && ex.hashes == stored;
            let passed = hash_ok && ex.expectations.iter().all(|e| e.passed);
            if keep {
                let opts = ServerOptions::new(data_dir);
                let store =
                    StoreHandle::open(opts.db_path()).map_err(|e| anyhow!("opening the store: {e}"))?;
                let stamp = u64::try_from(artha_api::envelope::wall_now().0).unwrap_or(0) << 8;
                for (i, which) in ex.runs.keys().enumerate() {
                    let rid = artha_core::ids::RunId::from_u64(stamp | i as u64);
                    runner::run_stored(&store, &defaults, &entry.case, which, &rid)
                        .map_err(|e| anyhow!("{}", e.message))?;
                    println!(
                        "kept      {which} run {rid} (data directory {})",
                        data_dir.display()
                    );
                }
            }
            if json {
                let r = CaseResult {
                    id: entry.case.id.clone(),
                    passed,
                    expectations: ex.expectations.clone(),
                    hashes: ex.hashes.clone(),
                    stored_hashes: stored,
                    hash_ok,
                    elapsed_ms: u64::try_from(t0.elapsed().as_millis()).unwrap_or(0),
                    error: None,
                    worked: ex.worked.clone(),
                };
                println!("{}", serde_json::to_string_pretty(&r)?);
            } else {
                print_run(&entry, &ex, &stored, t0.elapsed().as_secs_f64());
            }
            Ok(if passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        CaseCmd::Check {
            group,
            workers: w,
            no_catalogue,
        } => check(
            &defaults,
            cases,
            group.as_deref(),
            workers(w),
            !no_catalogue && group.is_none(),
        ),
        CaseCmd::Doc { root, check } => doc_cmd(&defaults, cases, &root, check),
        CaseCmd::Bless { ids, all } => {
            let es = entries(cases, None)?;
            let chosen: Vec<&CaseEntry> = es.iter().filter(|e| all || ids.contains(&e.case.id)).collect();
            if chosen.is_empty() {
                bail!("no case to bless (give ids or --all)");
            }
            for id in &ids {
                if !es.iter().any(|e| &e.case.id == id) {
                    bail!("no case {id}");
                }
            }
            for e in chosen {
                let ex = runner::execute(&defaults, &e.case)
                    .map_err(|x| anyhow!("{}: {}", e.case.id, x.message))?;
                runner::write_hashes(&e.hash_path(), &ex.hashes).map_err(|x| anyhow!("{}", x.message))?;
                let ok = ex.expectations.iter().all(|x| x.passed);
                println!(
                    "blessed   {:<44} {}{}",
                    e.case.id,
                    ex.hashes
                        .iter()
                        .map(|(k, v)| format!("{k} {}", &v[..12]))
                        .collect::<Vec<_>>()
                        .join(", "),
                    if ok { "" } else { "  (expectations FAIL)" }
                );
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn level(c: &CaseFile) -> &'static str {
    match c.level {
        artha_api::cases::Level::Run => "run",
        artha_api::cases::Level::Unit => "unit",
    }
}

fn short(v: &Value) -> String {
    let s = match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    if s.chars().count() > 160 {
        format!("{}…", s.chars().take(160).collect::<String>())
    } else {
        s
    }
}

fn print_run(entry: &CaseEntry, ex: &runner::Executed, stored: &BTreeMap<String, String>, secs: f64) {
    let c = &entry.case;
    println!("case      {} — {}", c.id, c.title);
    println!("shows     {}", c.shows);
    println!("level     {}", level(c));
    for (k, r) in &ex.runs {
        println!(
            "run       {k}: seed {}, {} sessions, status {}, {} events, config {}",
            r.config.seed,
            r.config.sessions,
            artha_api::cases::rows::wire(&r.status),
            r.events.len(),
            &r.config.config_hash[..12]
        );
    }
    if let Some(w) = &ex.worked {
        println!(
            "worked    {}",
            serde_json::to_string_pretty(w).unwrap_or_default()
        );
    }
    println!();
    for e in &ex.expectations {
        let keys: Vec<String> = e
            .expected
            .iter()
            .map(|(k, v)| format!("{k}={}", short(v)))
            .collect();
        println!(
            "{}  {}{} {}  [{} matched]",
            if e.passed { "PASS" } else { "FAIL" },
            e.kind,
            if e.run == "main" || e.run == "unit" {
                String::new()
            } else {
                format!("({})", e.run)
            },
            keys.join(" "),
            e.matched
        );
        println!("      observed {}", short(&e.observed));
        println!("      rule     {}", e.note);
    }
    println!();
    for (k, h) in &ex.hashes {
        let s = stored.get(k).map_or("none", String::as_str);
        println!(
            "hash      {k} {} (stored {}) {}",
            &h[..16],
            &s[..s.len().min(16)],
            if s == h {
                "ok"
            } else {
                "DIFFERS: review, then artha case bless"
            }
        );
    }
    println!("seconds   {secs:.2}");
    println!("notice    {}", artha_core::eval::SYNTHETIC_NOTICE);
}

fn check(
    defaults: &artha_api::RunDefaults,
    cases: &Path,
    group: Option<&str>,
    workers: usize,
    with_catalogue: bool,
) -> Result<ExitCode> {
    let es = entries(cases, group)?;
    let t0 = std::time::Instant::now();
    let results = runner::run_all(defaults, &es, workers);
    let mut per_group: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut failed = 0;
    for (e, r) in es.iter().zip(&results) {
        let g = per_group.entry(e.case.group().to_owned()).or_default();
        g.0 += 1;
        let detail = if let Some(err) = &r.error {
            format!("error: {err}")
        } else if !r.hash_ok {
            format!(
                "{}/{} expectations, output hash differs from the stored one",
                r.passed_count(),
                r.expectations.len()
            )
        } else {
            format!("{}/{} expectations", r.passed_count(), r.expectations.len())
        };
        if r.passed {
            g.1 += 1;
        } else {
            failed += 1;
        }
        println!(
            "{}  {:<44} {:<4} {:>6} ms  {detail}",
            if r.passed { "PASS" } else { "FAIL" },
            r.id,
            level(&e.case),
            r.elapsed_ms
        );
    }
    println!();
    for (g, (n, ok)) in &per_group {
        println!("group     {g:<12} {ok}/{n}");
    }
    let mut code = if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    };
    println!(
        "total     {} cases, {} passed, {failed} failed, {:.1} s wall ({workers} workers)",
        results.len(),
        results.len() - failed,
        t0.elapsed().as_secs_f64()
    );
    if with_catalogue {
        let excuses = catalogue::load_excuses(cases).map_err(|e| anyhow!(e))?;
        let c = catalogue::check_with(es.iter().map(|e| &e.case), &excuses);
        let members = catalogue::members().len();
        for e in &c.excused {
            println!("catalogue EXCUSED {}: {}", e.member, e.reason);
        }
        for t in &c.uncovered {
            println!("catalogue UNCOVERED {t}");
        }
        for (id, t) in &c.unknown {
            println!("catalogue UNKNOWN tag {t} in {id}");
        }
        for (t, why) in &c.bad_excuses {
            println!("catalogue BAD EXCUSE {t}: {why}");
        }
        println!(
            "catalogue {} of {members} members covered, {} excused with a reason (uncovered.toml), {} uncovered, {} unknown tags, {} bad excuses",
            members - c.uncovered.len() - c.excused.len(),
            c.excused.len(),
            c.uncovered.len(),
            c.unknown.len(),
            c.bad_excuses.len()
        );
        if !c.ok() {
            code = ExitCode::FAILURE;
        }
    }
    Ok(code)
}

/// One case's execution for the pages, and whether it passed with its stored hashes.
type DocRun = Result<(runner::Executed, bool)>;

fn doc_cmd(defaults: &artha_api::RunDefaults, cases: &Path, root: &Path, check: bool) -> Result<ExitCode> {
    let es = entries(cases, None)?;
    // Each case runs on its own worker thread; the pages are assembled in case order afterwards.
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: Vec<std::sync::Mutex<Option<DocRun>>> =
        es.iter().map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..workers(None).clamp(1, es.len().max(1)) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(e) = es.get(i) else { break };
                    let r = runner::execute(defaults, &e.case)
                        .map_err(|x| anyhow!("{}: {}", e.case.id, x.message))
                        .map(|ex| {
                            let stored = runner::read_hashes(&e.hash_path());
                            let ok = ex.hashes == stored && ex.expectations.iter().all(|x| x.passed);
                            (ex, ok)
                        });
                    // A poisoned slot only means another worker panicked; the scope re-raises that panic.
                    *slots[i].lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(r);
                }
            });
        }
    });
    let mut executed = BTreeMap::new();
    for (e, slot) in es.iter().zip(slots) {
        let r = slot
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .ok_or_else(|| anyhow!("{}: not run", e.case.id))??;
        executed.insert(e.case.id.clone(), r);
    }
    let mut pages = BTreeMap::new();
    for e in &es {
        let p = format!("docs/examples/{}.md", e.case.group());
        if let Ok(t) = std::fs::read_to_string(root.join(&p)) {
            pages.insert(p, t);
        }
    }
    let excuses = catalogue::load_excuses(cases).map_err(|e| anyhow!(e))?;
    let files = doc::files(&es, &executed, &pages, &excuses);
    let mut stale = 0;
    for f in &files {
        let path = root.join(&f.path);
        let current = std::fs::read_to_string(&path).unwrap_or_default();
        if current == f.text {
            continue;
        }
        if check {
            println!("stale     {}", f.path);
            stale += 1;
        } else {
            if let Some(d) = path.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(&path, &f.text).with_context(|| format!("writing {}", path.display()))?;
            println!("wrote     {}", f.path);
        }
    }
    // Files under the generated folders that no case produces any more (a renamed or removed
    // case): stale under --check, deleted otherwise. Hand-written pages (README.md) are kept.
    let expected: std::collections::BTreeSet<&str> = files.iter().map(|f| f.path.as_str()).collect();
    for dir in ["docs/examples", "docs/assets/cases"] {
        let Ok(rd) = std::fs::read_dir(root.join(dir)) else {
            continue;
        };
        let mut names: Vec<String> = rd
            .filter_map(|d| d.ok()?.file_name().into_string().ok())
            .filter(|n| {
                let ext = Path::new(n).extension().and_then(|e| e.to_str()).unwrap_or("");
                n != "README.md" && (ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("svg"))
            })
            .collect();
        names.sort();
        for n in names {
            let rel = format!("{dir}/{n}");
            if expected.contains(rel.as_str()) {
                continue;
            }
            if check {
                println!("orphan    {rel}");
                stale += 1;
            } else {
                std::fs::remove_file(root.join(&rel)).with_context(|| format!("removing {rel}"))?;
                println!("removed   {rel}");
            }
        }
    }
    if check && !root.join("docs/examples/README.md").exists() {
        println!("missing   docs/examples/README.md (the hand-written introduction)");
        stale += 1;
    }
    if check {
        println!("case doc --check: {stale} stale of {} files", files.len());
        return Ok(if stale == 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }
    Ok(ExitCode::SUCCESS)
}

/// Writes one `--dump` line to stdout. `Ok(false)` when the reader has closed the pipe
/// (`artha case run … --dump fill | head -1`): the caller stops quietly, where `println!` panics.
fn emit(out: &mut impl std::io::Write, line: &str) -> Result<bool> {
    match writeln!(out, "{line}").and_then(|()| out.flush()) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(false),
        Err(e) => Err(e.into()),
    }
}
