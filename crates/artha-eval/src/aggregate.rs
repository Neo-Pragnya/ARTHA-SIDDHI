//! Multi-seed backtest aggregation (docs/11 §4.3–4.4, §8).

use crate::calibration::calibration;
use crate::input::{GroupBy, ShadowTally};
use crate::metrics::{MIN_TRADES, daily_returns, groups_indexed, session_of, stats_over};
use crate::record::InferenceRecord;
use crate::sharpe::{SESSIONS_PER_YEAR, deflated_sharpe, psr, sharpe, sharpe_daily, sortino};
use crate::stats::{mean, percentile_sorted, sorted};
use crate::truth::TruthTally;
use artha_core::eval::{
    AbstainCount, BacktestReport, EquityBandPoint, EvalSummary, GroupSet, RiskCodeCount, SeedResult, Spread,
};
use artha_core::money::Money;
use artha_core::plan::{AbstainCode, TradePlan};
use artha_core::risk::RiskCode;
use artha_core::time::{TradingDay, Ts};
use artha_core::trade::{PlanResolution, Trade};
use artha_core::truth::TruthSession;
use std::collections::{BTreeMap, BTreeSet};

/// Everything one seed's run contributes to a backtest report.
#[derive(Debug, Clone, PartialEq)]
pub struct SeedRun {
    /// Seed, run id, per-seed summary and output hash.
    pub result: SeedResult,
    /// Closed trades.
    pub trades: Vec<Trade>,
    /// Session-close equity `E_1..E_D` (`E_0` is `result.summary.start_equity`).
    pub equity_daily: Vec<(TradingDay, Money)>,
    /// Every proposed plan with its shadow resolution.
    pub resolutions: Vec<(TradePlan, PlanResolution)>,
    /// The generator's truth for the run's sessions.
    pub truth: Vec<TruthSession>,
    /// What inference said.
    pub record: InferenceRecord,
}

/// Identity and trial count of a backtest, supplied by the caller (engine or store).
#[derive(Debug, Clone, PartialEq)]
pub struct BacktestMeta {
    /// Report id.
    pub report_id: String,
    /// Label.
    pub label: Option<String>,
    /// Config hash shared by every seed.
    pub config_hash: String,
    /// `MARKET_MODEL_VERSION` of the generator.
    pub market_model_version: u32,
    /// "running" | "completed" | "failed".
    pub status: String,
    /// Annualised pooled Sharpe (`BacktestReport::pooled.sharpe`) of every *other* distinct
    /// configuration with a stored report in the same label family; this one is added here.
    pub other_trial_sharpes: Vec<f64>,
    /// Other configurations tried that have no Sharpe (a sweep point with no return series): they
    /// count in `trials` but cannot enter the deflated Sharpe's variance (WP-46).
    pub extra_trials: u32,
    /// Seed of the pooled expectancy bootstrap.
    pub seed: u64,
    /// The configurations exercise the machinery (`RunConfig::is_exercise`): the notice says so.
    pub exercise: bool,
    /// The configurations run on the null market (`RunConfig::is_null_market`, ADR 017): the
    /// notice carries `NULL_MARKET_NOTICE`.
    pub null_market: bool,
}

/// Median and 5th–95th percentile; zeros when no seed has a value.
fn spread(values: &[f64]) -> Spread {
    let s = sorted(values);
    Spread {
        median: percentile_sorted(&s, 0.5).unwrap_or(0.0),
        p05: percentile_sorted(&s, 0.05).unwrap_or(0.0),
        p95: percentile_sorted(&s, 0.95).unwrap_or(0.0),
    }
}

/// The spread of the values that exist; `None` when there are none (so a report never shows 0 for "no value").
fn spread_some(values: impl Iterator<Item = Option<f64>>) -> Option<Spread> {
    let v: Vec<f64> = values.flatten().collect();
    (!v.is_empty()).then(|| spread(&v))
}

fn mean_some(xs: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    mean(&xs.flatten().collect::<Vec<_>>())
}

/// Aggregates per-seed runs into a `BacktestReport`; the result does not depend on the order of `seeds`.
///
/// Cross-seed spreads use each seed's summary (expectancy and Sharpe only where defined). The pooled
/// summary treats the seeds' sessions as one sequence (seed order): trade statistics over all trades,
/// Sharpe family over the concatenated daily returns, equity and counts summed, drawdowns the worst seed,
/// exposure, turnover, fill rate and cost share the mean over seeds. `trials` is
/// `other_trial_sharpes.len() + 1 + extra_trials` and `dsr` the deflated Sharpe of the pooled daily returns.
pub fn aggregate(mut seeds: Vec<SeedRun>, meta: &BacktestMeta) -> BacktestReport {
    seeds.sort_by(|a, b| {
        (a.result.seed, &a.result.output_hash, &a.result.run_id.0).cmp(&(
            b.result.seed,
            &b.result.output_hash,
            &b.result.run_id.0,
        ))
    });

    // Pooled session sequence: each seed's sessions in order, seeds in seed order.
    let mut items: Vec<(usize, TradingDay, &Trade)> = Vec::new();
    let mut offset = 0usize;
    let mut returns = Vec::new();
    let mut resolutions = Vec::new();
    let mut truth = TruthTally::default();
    for s in &seeds {
        let mut days: BTreeSet<TradingDay> = s.equity_daily.iter().map(|(d, _)| *d).collect();
        days.extend(s.trades.iter().map(session_of));
        let index: BTreeMap<TradingDay, usize> =
            days.iter().enumerate().map(|(i, d)| (*d, offset + i)).collect();
        for t in &s.trades {
            let d = session_of(t);
            if let Some(&i) = index.get(&d) {
                items.push((i, d, t));
            }
        }
        offset += days.len();
        returns.extend(daily_returns(s.result.summary.start_equity, &s.equity_daily));
        resolutions.extend(s.resolutions.iter().cloned());
        truth.add(&s.truth, &s.record);
    }
    let mut per_session: Vec<Vec<&Trade>> = vec![Vec::new(); offset];
    for &(i, _, t) in &items {
        per_session[i].push(t);
    }
    let shadow = ShadowTally::from_resolutions(&resolutions);
    let overall = stats_over("all", &per_session, meta.seed, Some(&shadow));

    let equity_band = equity_band(&seeds);
    let summaries: Vec<&EvalSummary> = seeds.iter().map(|s| &s.result.summary).collect();
    let pooled = pooled_summary(&summaries, overall, &returns);

    let mut trial_sharpes: Vec<f64> = meta
        .other_trial_sharpes
        .iter()
        .map(|s| s / SESSIONS_PER_YEAR.sqrt())
        .collect();
    if let Some(sr) = sharpe_daily(&returns) {
        trial_sharpes.push(sr);
    }
    let dsr = if pooled.overall.trades >= MIN_TRADES {
        deflated_sharpe(&returns, &trial_sharpes)
    } else {
        None
    };

    BacktestReport {
        report_id: meta.report_id.clone(),
        label: meta.label.clone(),
        config_hash: meta.config_hash.clone(),
        synthetic: summaries.iter().all(|s| s.synthetic),
        market_model_version: meta.market_model_version,
        status: meta.status.clone(),
        net_return: spread(&summaries.iter().map(|s| s.net_return).collect::<Vec<_>>()),
        expectancy_r: spread_some(summaries.iter().map(|s| s.overall.expectancy_r)),
        sharpe: spread_some(summaries.iter().map(|s| s.sharpe)),
        max_drawdown: spread(&summaries.iter().map(|s| s.max_drawdown).collect::<Vec<_>>()),
        positive_share: if summaries.is_empty() {
            0.0
        } else {
            summaries.iter().filter(|s| s.net_return > 0.0).count() as f64 / summaries.len() as f64
        },
        groups: GroupBy::ALL
            .iter()
            .map(|by| GroupSet {
                by: by.as_str().to_owned(),
                stats: groups_indexed(&items, offset, *by, meta.seed),
            })
            .collect(),
        calibration: calibration(&resolutions),
        truth: truth.report(),
        trials: meta.other_trial_sharpes.len() as u32 + 1 + meta.extra_trials,
        dsr,
        notice: artha_core::eval::notice_for(meta.exercise, meta.null_market),
        equity_band,
        pooled,
        seeds: seeds.into_iter().map(|s| s.result).collect(),
    }
}

/// The across-seed equity band (docs/11 §4.3): for each reported session index `i` (0 = the first), the
/// 5th, 50th and 95th percentiles over the seeds that have that session of `E_{i+1} / E_0`, where `E_0` is
/// the seed's starting equity. Seeds with a non-positive starting equity are left out.
pub fn equity_band(seeds: &[SeedRun]) -> Vec<EquityBandPoint> {
    let len = seeds.iter().map(|s| s.equity_daily.len()).max().unwrap_or(0);
    (0..len)
        .filter_map(|i| {
            let xs: Vec<f64> = seeds
                .iter()
                .filter(|s| s.result.summary.start_equity.micros() > 0)
                .filter_map(|s| {
                    let e0 = s.result.summary.start_equity.dollars();
                    s.equity_daily.get(i).map(|(_, e)| e.dollars() / e0)
                })
                .collect();
            let v = sorted(&xs);
            Some(EquityBandPoint {
                day_index: u32::try_from(i).ok()?,
                p05: percentile_sorted(&v, 0.05)?,
                p50: percentile_sorted(&v, 0.5)?,
                p95: percentile_sorted(&v, 0.95)?,
            })
        })
        .collect()
}

/// Pooled summary over seeds (see `aggregate`).
fn pooled_summary(
    summaries: &[&EvalSummary],
    overall: artha_core::eval::GroupStats,
    returns: &[f64],
) -> EvalSummary {
    let start: Money = summaries.iter().map(|s| s.start_equity).sum();
    let equity: Money = summaries.iter().map(|s| s.equity).sum();
    let mut abst: BTreeMap<AbstainCode, u32> = BTreeMap::new();
    let mut rej: BTreeMap<RiskCode, u32> = BTreeMap::new();
    for s in summaries {
        for a in &s.abstentions {
            *abst.entry(a.code).or_insert(0) += a.count;
        }
        for r in &s.rejections {
            *rej.entry(r.code).or_insert(0) += r.count;
        }
    }
    let enough = overall.trades >= MIN_TRADES;
    EvalSummary {
        as_of: summaries.iter().map(|s| s.as_of).max().unwrap_or(Ts::EPOCH),
        synthetic: summaries.iter().all(|s| s.synthetic),
        sessions: summaries.iter().map(|s| s.sessions).sum(),
        start_equity: start,
        equity,
        net_return: if start > Money::ZERO {
            equity.dollars() / start.dollars() - 1.0
        } else {
            0.0
        },
        overall,
        max_drawdown: summaries.iter().map(|s| s.max_drawdown).fold(0.0, f64::max),
        max_drawdown_intraday: summaries
            .iter()
            .map(|s| s.max_drawdown_intraday)
            .fold(0.0, f64::max),
        sharpe: if enough { sharpe(returns) } else { None },
        sortino: if enough { sortino(returns) } else { None },
        psr: if enough { psr(returns, 0.0) } else { None },
        sharpe_note: format!(
            "daily returns, {} sessions over {} seeds, risk-free rate 0",
            returns.len(),
            summaries.len()
        ),
        exposure: mean(&summaries.iter().map(|s| s.exposure).collect::<Vec<_>>()).unwrap_or(0.0),
        turnover: mean(&summaries.iter().map(|s| s.turnover).collect::<Vec<_>>()).unwrap_or(0.0),
        fill_rate: mean_some(summaries.iter().map(|s| s.fill_rate)),
        cost_share: mean_some(summaries.iter().map(|s| s.cost_share)),
        plans_proposed: summaries.iter().map(|s| s.plans_proposed).sum(),
        plans_funded: summaries.iter().map(|s| s.plans_funded).sum(),
        plans_entered: summaries.iter().map(|s| s.plans_entered).sum(),
        abstentions: abst
            .into_iter()
            .map(|(code, count)| AbstainCount { code, count })
            .collect(),
        rejections: rej
            .into_iter()
            .map(|(code, count)| RiskCodeCount { code, count })
            .collect(),
    }
}
