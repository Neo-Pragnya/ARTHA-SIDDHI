//! The subcommands. Results are on a synthetic market and say so.

use crate::config::{Loaded, load};
use crate::{Cli, Cmd, logging};
use anyhow::{Context, Result, anyhow, bail};
use artha_api::backtest::{
    BacktestPlan, SweepHead, SweepSummary, compare_reports, report_id, run_sweep, sweep_id, write_sweep_file,
};
use artha_api::methods;
use artha_api::state::RunOverrides;
use artha_api::{AppState, ServerOptions, StoreHandle, check_bind};
use artha_core::config::MarketPreset;
use artha_core::eval::{BacktestReport, EXERCISE_NOTICE, NULL_MARKET_NOTICE, SYNTHETIC_NOTICE};
use artha_core::run::{Preset, RunMode};
use artha_core::time::TradingDay;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::AtomicU32;

/// Default path of the committed contract.
const OPENAPI_PATH: &str = "web/openapi.json";

/// Runs one subcommand.
pub fn run(cli: Cli) -> Result<ExitCode> {
    if let Cmd::Openapi { check, out } = &cli.command {
        return openapi(*check, out.as_deref());
    }
    let loaded = load(&cli.config)?;
    let data_dir = cli
        .data_dir
        .clone()
        .unwrap_or_else(|| PathBuf::from(&loaded.app.data_dir));
    match cli.command {
        Cmd::Serve {
            bind,
            preset,
            market_preset,
        } => serve(
            &loaded,
            &data_dir,
            &cli.cases,
            bind,
            preset.as_deref(),
            market_preset.as_deref(),
        ),
        Cmd::Backtest {
            seeds,
            sessions,
            universe,
            label,
            workers,
            start_day,
            burn_in_sessions,
            preset,
            market_preset,
            json,
            timing,
            keep_events,
            set,
            sweep,
            strategies,
        } => {
            logging::init(&loaded.app.log, &data_dir)?;
            let code = backtest(
                &loaded,
                &data_dir,
                &BacktestArgs {
                    seeds: &seeds,
                    sessions,
                    universe,
                    label,
                    workers,
                    start_day: start_day.as_deref(),
                    burn_in_sessions,
                    preset: preset.as_deref(),
                    market_preset: market_preset.as_deref(),
                    json,
                    keep_events,
                    set: &set,
                    sweep: &sweep,
                    strategies: strategies.as_deref(),
                },
            )?;
            if timing {
                print_stage_times();
            }
            Ok(code)
        }
        Cmd::Gen {
            seed,
            sessions,
            universe,
            symbol,
        } => gen_market(&loaded, seed, sessions, universe, symbol.as_deref()),
        Cmd::Report { id, json } => report(&data_dir, id.as_deref(), json),
        Cmd::Compare {
            report_a,
            report_b,
            unpaired,
            json,
        } => compare(&data_dir, &report_a, &report_b, !unpaired, json),
        Cmd::Reproduce { report_id, workers } => reproduce(&data_dir, &report_id, workers),
        Cmd::Case { cmd } => crate::case_cmd::run(&loaded, &data_dir, &cli.cases, cmd),
        Cmd::Openapi { .. } => Ok(ExitCode::SUCCESS),
    }
}

fn serve(
    loaded: &Loaded,
    data_dir: &Path,
    cases_dir: &Path,
    bind: Option<String>,
    preset: Option<&str>,
    market_preset: Option<&str>,
) -> Result<ExitCode> {
    let mut defaults = loaded.defaults.clone();
    defaults.preset = preset.map(Preset::parse).transpose().map_err(|e| anyhow!(e))?;
    defaults.market_preset = market_preset
        .map(MarketPreset::parse)
        .transpose()
        .map_err(|e| anyhow!(e))?;
    let state_preset = defaults.preset;
    let null_default = defaults
        .market_preset
        .map_or(defaults.market.drift_scale, MarketPreset::drift_scale)
        == 0.0;
    let bind = bind.unwrap_or_else(|| loaded.app.server.bind.clone());
    let addr: SocketAddr = bind.parse().with_context(|| format!("bad bind address {bind}"))?;
    check_bind(addr, &loaded.app.server).map_err(|e| anyhow!(e))?;
    logging::init(&loaded.app.log, data_dir)?;
    let mut opts = ServerOptions::new(data_dir);
    opts.cases_dir = cases_dir.to_path_buf();
    if loaded.app.server.allow_remote {
        opts.access_token = Some(loaded.app.server.access_token.clone());
    }
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async move {
        let state = AppState::new(opts, defaults).map_err(|e| anyhow!(e))?;
        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .with_context(|| format!("binding {addr}"))?;
        let local = listener.local_addr()?;
        println!("artha: listening on http://{local} (synthetic market; no live trading)");
        if state_preset == Some(Preset::Exercise) {
            println!("artha: preset exercise. {EXERCISE_NOTICE}");
        }
        if null_default {
            println!("artha: market preset null. {NULL_MARKET_NOTICE}");
        }
        tracing::info!(%local, console = artha_api::console::is_built(), "server started");
        let shutdown = async {
            let _ = tokio::signal::ctrl_c().await;
        };
        artha_api::serve(listener, state, shutdown).await?;
        Ok::<_, anyhow::Error>(())
    })?;
    Ok(ExitCode::SUCCESS)
}

/// Parses `1..3` (inclusive), `1,2,3` or `7`.
pub fn parse_seeds(s: &str) -> Result<Vec<u64>> {
    let s = s.trim();
    if let Some((a, b)) = s.split_once("..") {
        let a: u64 = a.trim().parse().context("seed range start")?;
        let b: u64 = b
            .trim_start_matches('=')
            .trim()
            .parse()
            .context("seed range end")?;
        if b < a {
            bail!("seed range {s} is empty");
        }
        return Ok((a..=b).collect());
    }
    s.split(',')
        .map(|x| x.trim().parse::<u64>().with_context(|| format!("bad seed {x}")))
        .collect()
}

/// The flags of `artha backtest`.
#[derive(Debug)]
struct BacktestArgs<'a> {
    seeds: &'a str,
    sessions: u32,
    universe: Option<u32>,
    label: Option<String>,
    workers: Option<usize>,
    start_day: Option<&'a str>,
    burn_in_sessions: Option<u32>,
    preset: Option<&'a str>,
    market_preset: Option<&'a str>,
    json: bool,
    keep_events: bool,
    set: &'a [String],
    sweep: &'a [String],
    strategies: Option<&'a [String]>,
}

fn backtest(loaded: &Loaded, data_dir: &Path, a: &BacktestArgs<'_>) -> Result<ExitCode> {
    let api = |e: artha_api::ApiError| anyhow!(e.message);
    let preset = a.preset.map(Preset::parse).transpose().map_err(|e| anyhow!(e))?;
    let market_preset = a
        .market_preset
        .map(MarketPreset::parse)
        .transpose()
        .map_err(|e| anyhow!(e))?;
    let seeds = parse_seeds(a.seeds)?;
    let start_day = a.start_day.map(parse_day).transpose()?;
    let mut sets = Vec::new();
    if let Some(ids) = a.strategies {
        sets.extend(methods::only_strategies(&loaded.defaults, ids).map_err(api)?);
    }
    for s in a.set {
        sets.push(methods::parse_set(s).map_err(api)?);
    }
    let sweeps = a
        .sweep
        .iter()
        .map(|s| methods::parse_sweep(s))
        .collect::<Result<Vec<_>, _>>()
        .map_err(api)?;
    let points = methods::grid(&sweeps).map_err(api)?;
    let opts = ServerOptions::new(data_dir);
    let store = StoreHandle::open(opts.db_path()).map_err(|e| anyhow!("opening the store: {e}"))?;
    let stamp = u64::try_from(artha_api::envelope::wall_now().0).unwrap_or(0) << 16;
    let mut plans = Vec::with_capacity(points.len());
    for (p, point) in points.iter().enumerate() {
        let mut all = sets.clone();
        all.extend(point.iter().cloned());
        let overrides = RunOverrides {
            market: a.universe.map(|u| serde_json::json!({ "universe_size": u })),
            burn_in_sessions: a.burn_in_sessions,
            preset,
            market_preset,
            sets: all,
            ..RunOverrides::default()
        };
        let base = stamp | ((p as u64 & 0xff) << 8);
        let mut configs = Vec::new();
        for (i, seed) in seeds.iter().enumerate() {
            let id = artha_core::ids::RunId::from_u64(base | (i as u64 & 0xff));
            let cfg = loaded
                .defaults
                .config(
                    id,
                    RunMode::Backtest,
                    *seed,
                    a.sessions,
                    start_day,
                    None,
                    a.label.clone(),
                    &overrides,
                )
                .map_err(api)?;
            configs.push(cfg);
        }
        plans.push(BacktestPlan {
            report_id: report_id(base | 0xff),
            label: a.label.clone(),
            configs,
            keep_events: a.keep_events,
        });
    }
    let threads = a
        .workers
        .unwrap_or(opts.backtest_workers)
        .clamp(1, seeds.len().max(1));
    let symbols = plans
        .first()
        .and_then(|p| p.configs.first())
        .map_or(0, |c| c.market.universe_size);
    let per = artha_engine::expected_worker_memory_mb(symbols);
    eprintln!(
        "artha: expected peak memory about {} MB ({threads} worker{} x {per} MB for {symbols} symbols)",
        per.saturating_mul(u32::try_from(threads).unwrap_or(u32::MAX)),
        if threads == 1 { "" } else { "s" }
    );
    let dones: Vec<AtomicU32> = plans.iter().map(|_| AtomicU32::new(0)).collect();
    let refs: Vec<&AtomicU32> = dones.iter().collect();
    let t0 = std::time::Instant::now();
    let reports = run_sweep(
        &store,
        &plans,
        a.workers.unwrap_or(opts.backtest_workers),
        &refs,
        Some(data_dir),
    )
    .map_err(api)?;
    if sweeps.is_empty() {
        let report = &reports[0];
        let path = data_dir.join("runs").join(&report.report_id).join("report.json");
        if a.json {
            println!("{}", serde_json::to_string_pretty(report)?);
        } else {
            print_headline(report);
            println!("seconds   {:.1}", t0.elapsed().as_secs_f64());
            println!("file      {}", path.display());
        }
        return Ok(ExitCode::SUCCESS);
    }
    let head = SweepHead {
        sweep_id: sweep_id(stamp | 0xffff),
        label: a.label.clone(),
        keys: sweeps.iter().map(|(k, _)| k.clone()).collect(),
        points,
    };
    let summary = head.summary(&reports);
    let path = write_sweep_file(data_dir, &summary).map_err(api)?;
    if a.json {
        println!("{}", serde_json::to_string_pretty(&summary)?);
    } else {
        print_sweep(&summary);
        println!("seconds   {:.1}", t0.elapsed().as_secs_f64());
        println!("file      {}", path.display());
    }
    Ok(ExitCode::SUCCESS)
}

fn print_sweep(s: &SweepSummary) {
    println!("sweep     {}", s.sweep_id);
    println!("label     {}", s.label.as_deref().unwrap_or("-"));
    println!("keys      {}", s.keys.join(", "));
    println!();
    println!(
        "point  report               trades   net median   expectancy   sharpe   trials   dsr     values"
    );
    for (i, p) in s.points.iter().enumerate() {
        println!(
            "{:<6} {:<20} {:>6}   {:>+9.2}%   {:>10}   {:>6}   {:>6}   {:>5}   {}",
            i + 1,
            p.report_id,
            p.trades,
            p.net_median * 100.0,
            p.expectancy_r
                .map_or_else(|| "n<30".to_owned(), |e| format!("{e:+.3} R")),
            p.sharpe.map_or_else(|| "-".to_owned(), |x| format!("{x:+.2}")),
            p.trials,
            p.dsr.map_or_else(|| "-".to_owned(), |x| format!("{x:.2}")),
            p.set
                .iter()
                .map(|e| format!("{}={}", e.key, e.value))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    println!();
    println!("notice    {}", s.notice);
}

fn open_reader(data_dir: &Path) -> Result<artha_store::Reader> {
    let db = ServerOptions::new(data_dir).db_path();
    if !db.exists() {
        bail!(
            "no database at {} (nothing has been run with this data directory yet; `artha backtest` creates it)",
            db.display()
        );
    }
    artha_store::Reader::open(&db).map_err(|e| anyhow!("{e}"))
}

fn compare(data_dir: &Path, a: &str, b: &str, paired: bool, json: bool) -> Result<ExitCode> {
    let reader = open_reader(data_dir)?;
    let c = compare_reports(&reader, a, b, paired).map_err(|e| anyhow!(e.message))?;
    if json {
        println!("{}", serde_json::to_string_pretty(&c)?);
        return Ok(ExitCode::SUCCESS);
    }
    println!(
        "compare   {} (A) and {} (B), {}",
        c.report_a,
        c.report_b,
        if c.paired { "paired by seed" } else { "unpaired" }
    );
    for m in &c.metrics {
        println!();
        println!("{}", m.metric);
        if c.paired {
            println!("  seed         A            B            B - A");
            for s in &m.per_seed {
                let f = |x: Option<f64>| x.map_or_else(|| "-".to_owned(), |v| format!("{v:+.6}"));
                println!("  {:<10} {:>12} {:>12} {:>12}", s.seed, f(s.a), f(s.b), f(s.diff));
            }
        }
        match (m.mean_diff, m.lo, m.hi) {
            (Some(d), Some(lo), Some(hi)) => {
                println!(
                    "  mean difference {d:+.6}, 90 % interval {lo:+.6} to {hi:+.6} (n = {})",
                    m.n
                );
            }
            (Some(d), _, _) => println!(
                "  mean difference {d:+.6} (n = {}; too few seeds for an interval)",
                m.n
            ),
            _ => println!("  no difference (the metric is undefined on one side)"),
        }
    }
    println!();
    println!("notice    {}", c.notice);
    Ok(ExitCode::SUCCESS)
}

fn reproduce(data_dir: &Path, report_id: &str, workers: Option<usize>) -> Result<ExitCode> {
    let reader = open_reader(data_dir)?;
    let w = workers.unwrap_or_else(|| ServerOptions::new(data_dir).backtest_workers);
    let rows = artha_api::backtest::reproduce(&reader, report_id, w).map_err(|e| anyhow!(e.message))?;
    println!("seed      config hash        output hash        result");
    let mut all = true;
    for r in &rows {
        all &= r.same;
        println!(
            "{:<9} {:<18} {:<18} {}",
            r.seed,
            &r.config_hash_now[..16.min(r.config_hash_now.len())],
            &r.output_hash_now[..16.min(r.output_hash_now.len())],
            if r.same { "same" } else { "DIFFERENT" }
        );
        if !r.same {
            println!(
                "          stored config {}  output {}",
                r.config_hash, r.output_hash
            );
        }
    }
    println!(
        "{} of {} seeds reproduced exactly",
        rows.iter().filter(|r| r.same).count(),
        rows.len()
    );
    Ok(if all { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// The per-stage wall-time table of this process (`--timing`).
fn print_stage_times() {
    let rows = artha_api::stage_times::global().table();
    let total: f64 = rows.iter().map(|r| r.total_ms).sum();
    println!("stage          count     total ms   share   p50 ms   p99 ms");
    for r in &rows {
        let share = if total > 0.0 {
            r.total_ms / total * 100.0
        } else {
            0.0
        };
        println!(
            "{:<13} {:>7} {:>12.1} {:>6.1}% {:>8.4} {:>8.4}",
            r.stage, r.count, r.total_ms, share, r.p50_ms, r.p99_ms
        );
    }
    println!("(wall time on the worker threads, summed; the market generation and the store are not stages)");
}

fn parse_day(s: &str) -> Result<TradingDay> {
    let d = chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").with_context(|| format!("bad day {s}"))?;
    TradingDay::from_ymd(
        chrono::Datelike::year(&d),
        chrono::Datelike::month(&d),
        chrono::Datelike::day(&d),
    )
    .ok_or_else(|| anyhow!("bad day {s}"))
}

fn print_headline(r: &BacktestReport) {
    let o = &r.pooled.overall;
    println!("report    {}", r.report_id);
    println!("label     {}", r.label.as_deref().unwrap_or("-"));
    println!("status    {}", r.status);
    println!(
        "seeds     {}",
        r.seeds
            .iter()
            .map(|s| s.seed.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );
    println!();
    println!("seed      trades   net return   expectancy   max drawdown");
    for s in &r.seeds {
        let m = &s.summary;
        println!(
            "{:<9} {:>6}   {:>+9.2}%   {:>10}   {:>11.2}%",
            s.seed,
            m.overall.trades,
            m.net_return * 100.0,
            m.overall
                .expectancy_r
                .map_or_else(|| "n<30".to_owned(), |e| format!("{e:+.3} R")),
            m.max_drawdown * 100.0
        );
    }
    println!();
    println!("trades    {} (all seeds)", o.trades);
    println!(
        "net       median {:+.2}%  p05 {:+.2}%  p95 {:+.2}% (across seeds)",
        r.net_return.median * 100.0,
        r.net_return.p05 * 100.0,
        r.net_return.p95 * 100.0
    );
    println!(
        "expect.   {}",
        o.expectancy_r.map_or_else(
            || "n too small (fewer than 30 trades pooled)".into(),
            |e| format!("{e:+.3} R pooled")
        )
    );
    println!("notice    {}", r.notice);
}

fn gen_market(
    loaded: &Loaded,
    seed: u64,
    sessions: u32,
    universe: Option<u32>,
    symbol: Option<&str>,
) -> Result<ExitCode> {
    let overrides = RunOverrides {
        market: universe.map(|u| serde_json::json!({ "universe_size": u })),
        ..RunOverrides::default()
    };
    let cfg = loaded
        .defaults
        .config(
            artha_core::ids::RunId::from_u64(seed),
            RunMode::Backtest,
            seed,
            sessions,
            None,
            None,
            None,
            &overrides,
        )
        .map_err(|e| anyhow!(e))?;
    let data = artha_api::regen::RegenData::generate(&cfg, sessions).map_err(|e| anyhow!(e))?;
    let from = artha_core::calendar::et_instant(cfg.start_day, 0, 0);
    if let Some(t) = symbol {
        let s = data
            .universe
            .by_ticker(t)
            .ok_or_else(|| anyhow!("unknown ticker {t}"))?;
        println!("ts,o,h,l,c,v,vwap,n,session");
        for b in data
            .bars(s.id, artha_core::time::Timeframe::M1)
            .iter()
            .filter(|b| b.ts >= from)
        {
            let session = serde_json::to_value(b.session)?;
            println!(
                "{},{},{},{},{},{},{},{},{}",
                b.ts.to_rfc3339(),
                b.o,
                b.h,
                b.l,
                b.c,
                b.v,
                b.vwap,
                b.n,
                session.as_str().unwrap_or("")
            );
        }
        return Ok(ExitCode::SUCCESS);
    }
    println!(
        "# synthetic market: seed {seed}, {} symbols, {} sessions from {}",
        data.universe.len(),
        data.sessions,
        cfg.start_day.date()
    );
    println!("# {SYNTHETIC_NOTICE}");
    println!("ticker,sector,day,open,high,low,close,volume");
    for info in &data.universe.symbols {
        for b in data
            .bars(info.id, artha_core::time::Timeframe::D1)
            .iter()
            .filter(|b| b.ts >= from)
        {
            let day =
                artha_core::calendar::Calendar::trading_day_of(&artha_core::calendar::UsEquityCalendar, b.ts);
            let sector = serde_json::to_value(info.sector)?;
            println!(
                "{},{},{},{:.4},{:.4},{:.4},{:.4},{:.0}",
                info.ticker,
                sector.as_str().unwrap_or(""),
                day.date(),
                b.o,
                b.h,
                b.l,
                b.c,
                b.v
            );
        }
    }
    println!("# catalysts {}, halts {}", data.catalysts.len(), data.halts.len());
    Ok(ExitCode::SUCCESS)
}

fn report(data_dir: &Path, id: Option<&str>, json: bool) -> Result<ExitCode> {
    let db = ServerOptions::new(data_dir).db_path();
    if !db.exists() {
        bail!(
            "no database at {} (nothing has been run with this data directory yet; `artha backtest` creates it)",
            db.display()
        );
    }
    let reader = artha_store::Reader::open(&db).map_err(|e| anyhow!("{e}"))?;
    if let Some(id) = id {
        let r = reader
            .report(id)
            .map_err(|e| anyhow!("{e}"))?
            .ok_or_else(|| anyhow!("report {id} not found"))?;
        if json {
            println!("{}", serde_json::to_string_pretty(&r)?);
        } else {
            print_headline(&r);
        }
        return Ok(ExitCode::SUCCESS);
    }
    let mut page = artha_store::Page::first(artha_store::MAX_LIMIT);
    println!("report_id,label,status,seeds,net_median");
    loop {
        let p = reader.reports(&page).map_err(|e| anyhow!("{e}"))?;
        for r in &p.items {
            println!(
                "{},{},{},{},{:+.4}",
                r.report_id,
                r.label.as_deref().unwrap_or(""),
                r.status,
                r.seeds.len(),
                r.net_return.median
            );
        }
        match p.next_cursor {
            Some(c) => page = artha_store::Page::after(artha_store::MAX_LIMIT, c),
            None => break,
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn openapi(check: bool, out: Option<&Path>) -> Result<ExitCode> {
    let doc = artha_api::openapi::document();
    if check {
        let path = out.unwrap_or(Path::new(OPENAPI_PATH));
        let committed =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        if committed != doc {
            eprintln!(
                "artha openapi --check: {} differs from the generated document; run `artha openapi --out {}`",
                path.display(),
                path.display()
            );
            return Ok(ExitCode::FAILURE);
        }
        println!("artha openapi --check: {} is up to date", path.display());
        return Ok(ExitCode::SUCCESS);
    }
    match out {
        Some(path) => {
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(path, &doc).with_context(|| format!("writing {}", path.display()))?;
            println!("wrote {}", path.display());
        }
        None => print!("{doc}"),
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_parse() {
        assert_eq!(parse_seeds("1..3").unwrap(), vec![1, 2, 3]);
        assert_eq!(parse_seeds("1..=2").unwrap(), vec![1, 2]);
        assert_eq!(parse_seeds("4,9").unwrap(), vec![4, 9]);
        assert_eq!(parse_seeds("7").unwrap(), vec![7]);
        assert!(parse_seeds("3..1").is_err());
        assert!(parse_seeds("x").is_err());
    }
}
