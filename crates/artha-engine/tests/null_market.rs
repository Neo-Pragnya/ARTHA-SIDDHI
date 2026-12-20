//! The null-market check (ADR 017, docs/13 §5 rule 9 and A13): on a market with no directional term
//! no rule has an edge, so an edge found there is look-ahead, an optimistic fill or a counting error.
//!
//! Slow: run in release with `make null-market`
//! (`cargo test --release -p artha-engine --test null_market -- --ignored --nocapture --test-threads 1`).
//! Check 1 (the sized check of the architect's amendment, docs/plan/wp-44-45-after-acceptance.md):
//! seeds 1–80 × 60 sessions × 200 symbols, exercise preset, the default 5 burn-in sessions; a power
//! floor (300 trades, 1,000 entered cases) and three conditions, each a mean within 3 standard
//! errors clustered by seed of its target. Check 2 and the three-market table: seeds 1–10. Seeds
//! run in parallel on a pool of `available_parallelism` threads; each test prints its wall time.
//!
//! Definitions (docs/13 §5; the readings are in docs/plan/contract-changes.md, WP-44):
//! - A trade's R after costs is `Trade.r` (net of spread, impact, slippage and fees).
//! - Its R before costs values every fill at the quote mid of the minute it filled in (the quote
//!   at that bar's close), so spread, impact, slippage and fees are all taken out:
//!   `Σ(sell qty·mid) − Σ(buy qty·mid)`, per share, over `r_per_share`.
//! - A trade's cost in R is `R_mid − R`, over the trades priced at the mids.
//! - A case is an entered plan resolution (real or shadow plan; one share, `PlanResolution.r`); its
//!   cost is what it paid against the mids of its entry and exit minutes, `R_mid − R`.
//! - Check 1: standard errors clustered by seed. The measurement row (check 2, the table):
//!   case SE clustered by seed-session; expectancy intervals are the 90 % stationary bootstrap over
//!   sessions of docs/11 §4.1.
//! - Also printed: the plans' own cost estimate, `est_cost_per_share / r_per_share`.
//!
//! Results are on a synthetic market: they test the machinery, and say nothing about any real market.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::cast_precision_loss
)]

use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::config::MarketPreset;
use artha_core::events::{InputEvent, OutputBody};
use artha_core::ids::{PlanId, RunId};
use artha_core::order::{Fill, OrderSide};
use artha_core::plan::TradePlan;
use artha_core::run::{Preset, RunConfig};
use artha_core::time::{TradingDay, Ts};
use artha_core::trade::ShadowOutcome;
use artha_engine::{RunOutcome, market_for, run_backtest_with};
use artha_eval::{BOOTSTRAP_REPS, MEAN_BLOCK, session_of, stationary_bootstrap_ci};
use artha_market::MarketProvider;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// Check 1's seeds (the amendment's sized check).
const CHECK1_SEEDS: std::ops::RangeInclusive<u64> = 1..=80;
/// Check 2's and the three-market table's seeds (comparable with the WP-44 record).
const SMALL_SEEDS: std::ops::RangeInclusive<u64> = 1..=10;
const SESSIONS: u32 = 60;
const UNIVERSE: u32 = 200;
/// Check 1's power floor.
const MIN_TRADES: usize = 300;
const MIN_CASES: usize = 1_000;
/// Check 1's bound, in clustered standard errors.
const Z_MAX: f64 = 3.0;

fn config(seed: u64, market: MarketPreset, exercise: bool) -> RunConfig {
    let mut cfg = artha_core::samples::run_config();
    cfg.id = RunId::from_u64(seed);
    cfg.seed = seed;
    cfg.sessions = SESSIONS;
    cfg.market.universe_size = UNIVERSE;
    market.apply(&mut cfg.market);
    if exercise {
        Preset::Exercise.apply(&mut cfg.strategies, &mut cfg.policy);
    }
    cfg.with_hash().expect("hash")
}

/// One trade or case: its seed, seed-session index, R, R at the quote mids (`None` when not
/// measurable) and the plan's estimated cost in R.
#[derive(Debug, Clone, Copy)]
struct Obs {
    seed: u64,
    session: usize,
    r: f64,
    r_mid: Option<f64>,
    est_cost: f64,
}

#[derive(Debug, Default)]
struct Measured {
    sessions: usize,
    trades: Vec<Obs>,
    cases: Vec<Obs>,
    targets: usize,
    stated_p: Vec<f64>,
    real_plans: usize,
    shadow_plans: usize,
}

/// A seed's run, its fills and the quote mid of every `(symbol, minute)` the measurement needs.
struct SeedRun {
    out: RunOutcome,
    fills: Vec<Fill>,
    mids: BTreeMap<(u32, Ts), f64>,
}

/// The quote mid of each needed `(symbol, ts)`: the symbol's latest valid quote at or before `ts`,
/// read from the run's market generated again (same seed, so the same quotes).
fn mids_at(cfg: &RunConfig, need: &BTreeSet<(Ts, u32)>) -> BTreeMap<(u32, Ts), f64> {
    let mut market = market_for(cfg).expect("market");
    market.set_truth_enabled(false);
    let _ = market.warmup();
    let syms: BTreeSet<u32> = need.iter().map(|(_, s)| *s).collect();
    let mut last: BTreeMap<u32, f64> = BTreeMap::new();
    let mut out = BTreeMap::new();
    let mut pending = need.iter().peekable();
    while let Some(session) = market.next_session() {
        for ev in &session.events {
            if let InputEvent::MinuteClose { quotes, .. } = ev {
                for (id, q) in quotes {
                    if syms.contains(&id.0) && q.bid > 0.0 && q.ask >= q.bid {
                        last.insert(id.0, f64::midpoint(q.bid, q.ask));
                    }
                }
            }
            while let Some((t, s)) = pending.next_if(|(t, _)| *t <= ev.ts()) {
                if let Some(m) = last.get(s) {
                    out.insert((*s, *t), *m);
                }
            }
        }
    }
    out
}

fn run_seed(seed: u64, market: MarketPreset, exercise: bool) -> SeedRun {
    let cfg = config(seed, market, exercise);
    let mut fills = Vec::new();
    let out = run_backtest_with(&cfg, |evs| {
        for e in evs {
            if let OutputBody::Filled(f) = &e.body {
                fills.push(f.clone());
            }
        }
    })
    .expect("run");
    let mut need: BTreeSet<(Ts, u32)> = fills.iter().map(|f| (f.ts, f.symbol.0)).collect();
    for (p, res) in &out.resolutions {
        if let Some(at) = res.entered {
            need.insert((at, p.symbol.0));
            need.insert((res.resolved, p.symbol.0));
        }
    }
    let mids = mids_at(&cfg, &need);
    SeedRun { out, fills, mids }
}

/// A trade valued at the mids of its fills, per share in R; `None` when its fills cannot be told
/// apart from another trade's (same symbol, overlapping times) or a mid is missing.
fn trade_r_mid(run: &SeedRun, t: &artha_core::trade::Trade, rps: f64) -> Option<f64> {
    let overlapping = run
        .out
        .trades
        .iter()
        .filter(|o| o.symbol == t.symbol && o.entry_ts <= t.exit_ts && t.entry_ts <= o.exit_ts)
        .count();
    if overlapping != 1 || rps <= 0.0 {
        return None;
    }
    let (mut value, mut bought, mut sold) = (0.0, 0, 0);
    for f in run
        .fills
        .iter()
        .filter(|f| f.symbol == t.symbol && t.entry_ts <= f.ts && f.ts <= t.exit_ts)
    {
        let mid = run.mids.get(&(f.symbol.0, f.ts))?;
        match f.side {
            OrderSide::Buy => {
                value -= mid * f.qty as f64;
                bought += f.qty;
            }
            OrderSide::Sell => {
                value += mid * f.qty as f64;
                sold += f.qty;
            }
        }
    }
    (bought == t.qty && sold == t.qty).then(|| value / t.qty as f64 / rps)
}

/// One seed reduced to its observations, with session indices local to the seed.
fn measure_seed(seed: u64, market: MarketPreset, exercise: bool) -> Measured {
    let run = run_seed(seed, market, exercise);
    let out = &run.out;
    let mut m = Measured::default();
    let days: BTreeMap<TradingDay, usize> = out
        .equity_daily
        .iter()
        .enumerate()
        .map(|(i, (d, _))| (*d, i))
        .collect();
    let n_days = out.equity_daily.len();
    let at = |d: TradingDay| days.get(&d).copied().unwrap_or(n_days);
    let plans: BTreeMap<PlanId, &TradePlan> = out.resolutions.iter().map(|(p, _)| (p.id, p)).collect();
    let cost = |p: &TradePlan| {
        if p.r_per_share > 0.0 {
            p.est_cost_per_share / p.r_per_share
        } else {
            0.0
        }
    };
    for t in &out.trades {
        let plan = t.plan.as_ref().and_then(|id| plans.get(id));
        m.trades.push(Obs {
            seed,
            session: at(session_of(t)),
            r: t.r,
            r_mid: plan.and_then(|p| trade_r_mid(&run, t, p.r_per_share)),
            est_cost: plan.map_or(0.0, |p| cost(p)),
        });
    }
    for (p, res) in &out.resolutions {
        if p.shadow_reason.is_some() {
            m.shadow_plans += 1;
        } else {
            m.real_plans += 1;
        }
        if res.entered.is_none() {
            continue;
        }
        let mid = |ts: Ts| run.mids.get(&(p.symbol.0, ts)).copied();
        let r_mid = match (res.entered.and_then(mid), mid(res.resolved)) {
            (Some(a), Some(b)) if p.r_per_share > 0.0 => Some((b - a) / p.r_per_share),
            _ => None,
        };
        m.cases.push(Obs {
            seed,
            session: at(UsEquityCalendar.trading_day_of(res.resolved)),
            r: res.r,
            r_mid,
            est_cost: cost(p),
        });
        m.targets += usize::from(res.outcome == ShadowOutcome::Target);
        m.stated_p.push(p.outcome.p_target.p);
    }
    m.sessions = n_days;
    m
}

/// Every seed measured on a pool of `available_parallelism` threads, merged in seed order (so the
/// result does not depend on which thread ran which seed).
fn run_all(seeds: std::ops::RangeInclusive<u64>, market: MarketPreset, exercise: bool) -> Measured {
    let seeds: Vec<u64> = seeds.collect();
    let workers = std::thread::available_parallelism()
        .map_or(4, std::num::NonZero::get)
        .min(seeds.len());
    let next = AtomicUsize::new(0);
    let slots: Vec<Mutex<Option<Measured>>> = seeds.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&seed) = seeds.get(i) else { break };
                    let one = measure_seed(seed, market, exercise);
                    *slots[i].lock().unwrap() = Some(one);
                }
            });
        }
    });
    let mut m = Measured::default();
    for slot in slots {
        let one = slot.into_inner().unwrap().expect("seed measured");
        let base = m.sessions;
        let shift = |o: Obs| Obs {
            session: base + o.session,
            ..o
        };
        m.trades.extend(one.trades.into_iter().map(shift));
        m.cases.extend(one.cases.into_iter().map(shift));
        m.targets += one.targets;
        m.stated_p.extend(one.stated_p);
        m.real_plans += one.real_plans;
        m.shadow_plans += one.shadow_plans;
        m.sessions += one.sessions;
    }
    m
}

fn mean(x: impl Iterator<Item = f64>) -> f64 {
    let (s, n) = x.fold((0.0, 0.0), |(s, n), v| (s + v, n + 1.0));
    if n > 0.0 { s / n } else { f64::NAN }
}

/// Mean of `f` over `obs` and its standard error clustered by `key` (`√(G/(G−1)·Σ_g e_g²) / n`,
/// `e_g` the sum of deviations from the mean in cluster `g`).
fn clustered<K: Ord>(obs: &[Obs], key: impl Fn(&Obs) -> K, f: impl Fn(&Obs) -> f64) -> (f64, f64) {
    let m = mean(obs.iter().map(&f));
    let mut by: BTreeMap<K, f64> = BTreeMap::new();
    for o in obs {
        *by.entry(key(o)).or_default() += f(o) - m;
    }
    let g = by.len() as f64;
    let ss: f64 = by.values().map(|v| v * v).sum();
    (m, (ss * g / (g - 1.0)).sqrt() / obs.len() as f64)
}

/// 90 % stationary-bootstrap interval of the mean of `f` over `obs` grouped by session.
fn interval(m: &Measured, obs: &[Obs], f: impl Fn(&Obs) -> f64) -> Option<(f64, f64)> {
    let mut per: Vec<Vec<f64>> = vec![Vec::new(); m.sessions];
    for t in obs {
        if let Some(v) = per.get_mut(t.session) {
            v.push(f(t));
        }
    }
    stationary_bootstrap_ci(&per, MEAN_BLOCK, BOOTSTRAP_REPS, 7).map(|i| (i.lo, i.hi))
}

fn mid(o: &Obs) -> f64 {
    o.r_mid.unwrap_or(f64::NAN)
}

/// The measurement row (check 2 and the three-market table).
#[derive(Debug)]
struct Row {
    trades: usize,
    per_session: f64,
    /// Trades whose R at the mids could be measured.
    priced: usize,
    before: f64,
    before_ci: Option<(f64, f64)>,
    after: f64,
    after_ci: Option<(f64, f64)>,
    trade_cost: f64,
    trade_est_cost: f64,
    cases: usize,
    case_r: f64,
    case_se: f64,
    case_cost: f64,
    case_est_cost: f64,
    /// The cases' mean R at the mids over its SE clustered by seed-session.
    z: f64,
}

fn row(m: &Measured) -> Row {
    let priced: Vec<Obs> = m.trades.iter().filter(|t| t.r_mid.is_some()).copied().collect();
    let cases: Vec<Obs> = m.cases.iter().filter(|c| c.r_mid.is_some()).copied().collect();
    let (case_r, case_se) = clustered(&cases, |o| o.session, |o| o.r);
    let (case_mid, mid_se) = clustered(&cases, |o| o.session, mid);
    Row {
        trades: m.trades.len(),
        per_session: m.trades.len() as f64 / m.sessions as f64,
        priced: priced.len(),
        before: mean(priced.iter().map(mid)),
        before_ci: interval(m, &priced, mid),
        after: mean(m.trades.iter().map(|t| t.r)),
        after_ci: interval(m, &m.trades, |t| t.r),
        trade_cost: mean(priced.iter().map(|t| mid(t) - t.r)),
        trade_est_cost: mean(m.trades.iter().map(|t| t.est_cost)),
        cases: cases.len(),
        case_r,
        case_se,
        case_cost: case_mid - case_r,
        case_est_cost: mean(cases.iter().map(|o| o.est_cost)),
        z: case_mid / mid_se,
    }
}

fn ci(c: Option<(f64, f64)>) -> String {
    c.map_or_else(|| "n/a".into(), |(a, b)| format!("[{a:+.3}, {b:+.3}]"))
}

fn print_header() {
    println!(
        "market    trades/priced per sess  R before costs (90% CI)    R after costs (90% CI)     cost real/est | cases  case R (SE)      cost real/est   z"
    );
}

fn print_row(name: &str, r: &Row) {
    println!(
        "{name:<9} {:>6}/{:<6} {:>8.3}  {:+.3} {:<20} {:+.3} {:<20} {:.3}/{:.3} | {:>6} {:+.3} ({:.3})  {:.3}/{:.3}   {:+.2}",
        r.trades,
        r.priced,
        r.per_session,
        r.before,
        ci(r.before_ci),
        r.after,
        ci(r.after_ci),
        r.trade_cost,
        r.trade_est_cost,
        r.cases,
        r.case_r,
        r.case_se,
        r.case_cost,
        r.case_est_cost,
        r.z
    );
}

/// One condition of check 1: `mean` within `Z_MAX` standard errors (`se`, clustered by seed) of
/// `target`. Prints its line and returns whether it passed.
fn condition(name: &str, n: usize, mean: f64, se: f64, target: f64) -> bool {
    let z = (mean - target) / se;
    let pass = z.abs() <= Z_MAX;
    println!(
        "{name}  n {n:>6}  mean {mean:+.4}  target {target:+.4}  SE {se:.4}  z {z:+.2}  detectable edge (3 SE) {:.4}  {}",
        Z_MAX * se,
        if pass { "PASS" } else { "FAIL" }
    );
    pass
}

#[test]
#[ignore = "slow: run with `make null-market` (release build)"]
fn null_market_check_1_exercise_preset_finds_no_edge() {
    let start = Instant::now();
    let m = run_all(CHECK1_SEEDS, MarketPreset::Null, true);
    let seeds = CHECK1_SEEDS.count();
    println!(
        "check 1: null market, exercise preset, seeds 1-80 ({seeds}) x {SESSIONS} sessions x {UNIVERSE} symbols; SE clustered by seed"
    );
    print_header();
    print_row("null", &row(&m));

    let priced: Vec<Obs> = m.trades.iter().filter(|t| t.r_mid.is_some()).copied().collect();
    let cases: Vec<Obs> = m.cases.iter().filter(|c| c.r_mid.is_some()).copied().collect();
    let by_seed = |o: &Obs| o.seed;
    let mut failures = Vec::new();

    let powered = m.trades.len() >= MIN_TRADES && m.cases.len() >= MIN_CASES;
    println!(
        "power floor: trades {} (need {MIN_TRADES}), entered cases {} (need {MIN_CASES}), priced trades {}, priced cases {}: {}",
        m.trades.len(),
        m.cases.len(),
        priced.len(),
        cases.len(),
        if powered { "PASS" } else { "FAIL (underpowered)" }
    );
    if !powered {
        failures.push(format!(
            "underpowered: {} trades and {} entered cases (need {MIN_TRADES} and {MIN_CASES})",
            m.trades.len(),
            m.cases.len()
        ));
    }

    let (before, before_se) = clustered(&priced, by_seed, mid);
    if !condition(
        "C1 trades, R before costs (mids)   ",
        priced.len(),
        before,
        before_se,
        0.0,
    ) {
        failures.push(format!(
            "C1: mean R before costs {before:+.4} is more than 3 SE ({before_se:.4}) from 0"
        ));
    }

    let (after, after_se) = clustered(&m.trades, by_seed, |t| t.r);
    let cost = mean(priced.iter().map(|t| mid(t) - t.r));
    if !condition(
        "C2 trades, R after costs vs -cost  ",
        m.trades.len(),
        after,
        after_se,
        -cost,
    ) {
        failures.push(format!(
            "C2: mean R after costs {after:+.4} is more than 3 SE ({after_se:.4}) from minus the mean cost {:+.4}",
            -cost
        ));
    }
    println!("   mean cost in R of the priced trades {cost:.4}");

    let (case_mid, case_se) = clustered(&cases, by_seed, mid);
    if !condition(
        "C3 cases, R at mids                ",
        cases.len(),
        case_mid,
        case_se,
        0.0,
    ) {
        failures.push(format!(
            "C3: mean case R at mids {case_mid:+.4} is more than 3 SE ({case_se:.4}) from 0"
        ));
    }

    let priced_ok = priced.len() * 10 >= m.trades.len() * 9;
    println!(
        "priced at mids: {} of {} trades ({:.1} %, need 90 %): {}",
        priced.len(),
        m.trades.len(),
        100.0 * priced.len() as f64 / m.trades.len().max(1) as f64,
        if priced_ok { "PASS" } else { "FAIL" }
    );
    if !priced_ok {
        failures.push(format!(
            "only {} of {} trades priced at the mids",
            priced.len(),
            m.trades.len()
        ));
    }
    println!("check 1 wall time {:.1} s", start.elapsed().as_secs_f64());
    assert!(failures.is_empty(), "check 1 failed: {}", failures.join("; "));
}

#[test]
#[ignore = "slow: run with `make null-market` (release build)"]
fn null_market_check_2_default_configuration_refuses_nearly_everything() {
    let start = Instant::now();
    let m = run_all(SMALL_SEEDS, MarketPreset::Null, false);
    let r = row(&m);
    let target_rate = m.targets as f64 / m.cases.len().max(1) as f64;
    println!(
        "check 2: null market, default configuration, seeds 1-10 x {SESSIONS} sessions x {UNIVERSE} symbols"
    );
    print_header();
    print_row("null", &r);
    println!(
        "real plans {}, shadow plans {}, entered cases {}, observed target rate {:.3}, mean stated p_target {:.3}",
        m.real_plans,
        m.shadow_plans,
        m.cases.len(),
        target_rate,
        mean(m.stated_p.iter().copied())
    );
    println!("check 2 wall time {:.1} s", start.elapsed().as_secs_f64());
    assert!(r.per_session <= 0.05, "{} trades per session", r.per_session);
    if let Some((lo, _)) = r.after_ci {
        assert!(lo <= 0.0, "expectancy interval {:?} wholly above 0", r.after_ci);
    }
}

#[test]
#[ignore = "slow: run with `make null-market` (release build)"]
fn exercise_measurement_on_three_markets() {
    let start = Instant::now();
    println!(
        "check 1's measurement on the three markets (exercise preset), seeds 1-10 x {SESSIONS} x {UNIVERSE}; a measurement, not a verdict"
    );
    print_header();
    for (name, p) in [
        ("standard", MarketPreset::Standard),
        ("hard", MarketPreset::Hard),
        ("null", MarketPreset::Null),
    ] {
        print_row(name, &row(&run_all(SMALL_SEEDS, p, true)));
    }
    println!(
        "three-market table wall time {:.1} s",
        start.elapsed().as_secs_f64()
    );
}
