//! Trade statistics, run summary and grouping (docs/11 §3).

use crate::bootstrap::{BOOTSTRAP_REPS, MEAN_BLOCK, stationary_bootstrap_ci};
use crate::input::{GroupBy, RunCounts, ShadowTally};
use crate::sharpe::{psr, sharpe, sortino};
use crate::stats::{mean, median, sorted};
use artha_core::calendar::{Calendar, UsEquityCalendar};
use artha_core::eval::{AbstainCount, EvalSummary, GroupStats, RiskCodeCount};
use artha_core::money::Money;
use artha_core::time::{TradingDay, Ts};
use artha_core::trade::Trade;
use std::collections::{BTreeMap, BTreeSet};

/// Fewest trades for which a ratio (win rate, expectancy, payoff, profit factor, …) is reported.
pub const MIN_TRADES: u32 = 30;

/// Share of the worst results averaged by the tail loss.
pub const TAIL_SHARE: f64 = 0.05;

/// The session a trade is attributed to: the America/New_York date of its exit.
pub fn session_of(trade: &Trade) -> TradingDay {
    UsEquityCalendar.trading_day_of(trade.exit_ts)
}

/// Mean of the worst `ceil(5% · n)` values (at least one); `None` for an empty slice.
fn tail_mean(rs: &[f64]) -> Option<f64> {
    if rs.is_empty() {
        return None;
    }
    let k = ((rs.len() as f64 * TAIL_SHARE).ceil() as usize).max(1);
    mean(&sorted(rs)[..k])
}

/// Statistics of the trades in `per_session` (trades grouped by session, sessions in order).
///
/// Ratios need `MIN_TRADES`; the expectancy interval also needs `MIN_SESSIONS` sessions. With a
/// non-empty `shadow` tally, target rate and mean `p_target` come from the shadow resolutions.
pub(crate) fn stats_over(
    key: &str,
    per_session: &[Vec<&Trade>],
    seed: u64,
    shadow: Option<&ShadowTally>,
) -> GroupStats {
    let trades: Vec<&Trade> = per_session.iter().flatten().copied().collect();
    let mut g = GroupStats::empty(key);
    g.trades = trades.len() as u32;
    g.wins = trades.iter().filter(|t| t.net > Money::ZERO).count() as u32;
    g.net = trades.iter().map(|t| t.net).sum();
    g.gross = trades.iter().map(|t| t.gross).sum();
    g.fees = trades.iter().map(|t| t.fees).sum();

    let holds: Vec<f64> = trades.iter().map(|t| f64::from(t.hold_min)).collect();
    g.median_hold_min = median(&holds);
    let slip_in: Vec<f64> = trades
        .iter()
        .map(|t| t.slip_entry_bps)
        .filter(|x| x.is_finite())
        .collect();
    let slip_out: Vec<f64> = trades
        .iter()
        .map(|t| t.slip_exit_bps)
        .filter(|x| x.is_finite())
        .collect();
    g.slip_entry_bps = mean(&slip_in);
    g.slip_exit_bps = mean(&slip_out);
    let stated: Vec<f64> = trades
        .iter()
        .filter_map(|t| t.p_target)
        .filter(|p| p.is_finite())
        .collect();
    g.mean_p_target = mean(&stated);

    if g.trades >= MIN_TRADES {
        let rs: Vec<f64> = trades.iter().map(|t| t.r).filter(|r| r.is_finite()).collect();
        g.win_rate = Some(f64::from(g.wins) / f64::from(g.trades));
        g.expectancy_r = mean(&rs);
        let per_r: Vec<Vec<f64>> = per_session
            .iter()
            .map(|s| s.iter().map(|t| t.r).filter(|r| r.is_finite()).collect())
            .collect();
        g.expectancy_ci = stationary_bootstrap_ci(&per_r, MEAN_BLOCK, BOOTSTRAP_REPS, seed);
        let wins: Vec<f64> = rs.iter().copied().filter(|r| *r > 0.0).collect();
        let losses: Vec<f64> = rs.iter().copied().filter(|r| *r < 0.0).collect();
        g.avg_win_r = mean(&wins);
        g.avg_loss_r = mean(&losses);
        g.payoff = match (g.avg_win_r, g.avg_loss_r) {
            (Some(w), Some(l)) if l < 0.0 => Some(w / l.abs()),
            _ => None,
        };
        let pos: Money = trades.iter().filter(|t| t.net > Money::ZERO).map(|t| t.net).sum();
        let neg: Money = trades.iter().filter(|t| t.net < Money::ZERO).map(|t| t.net).sum();
        g.profit_factor = if neg.is_zero() {
            None
        } else {
            Some(pos.dollars() / neg.dollars().abs())
        };
        g.tail_r = tail_mean(&rs);
        g.target_rate = Some(trades.iter().filter(|t| t.hit_target).count() as f64 / f64::from(g.trades));
    }

    if let Some(s) = shadow.filter(|s| s.entered > 0) {
        g.mean_p_target = Some(s.p_target_sum / f64::from(s.entered));
        g.target_rate = (s.entered >= MIN_TRADES).then(|| f64::from(s.target) / f64::from(s.entered));
    }
    g
}

/// Maximum drawdown `max_d (1 − E_d / max_{s≤d} E_s)` of an equity path (0 for an empty path).
pub fn max_drawdown(path: impl IntoIterator<Item = Money>) -> f64 {
    let mut peak: Option<Money> = None;
    let mut worst = 0.0f64;
    for e in path {
        let p = match peak {
            Some(p) if p >= e => p,
            _ => e,
        };
        peak = Some(p);
        if p > Money::ZERO {
            worst = worst.max(1.0 - e.dollars() / p.dollars());
        }
    }
    worst
}

/// Daily returns `E_d / E_{d−1} − 1` of `start` followed by the session closes (skips non-positive bases).
pub fn daily_returns(start: Money, closes: &[(TradingDay, Money)]) -> Vec<f64> {
    let mut prev = start;
    let mut out = Vec::with_capacity(closes.len());
    for &(_, e) in closes {
        if prev > Money::ZERO {
            out.push(e.dollars() / prev.dollars() - 1.0);
        }
        prev = e;
    }
    out
}

/// Sessions of a run: the given days plus the exit day of every trade, ascending and unique.
fn session_days(days: impl IntoIterator<Item = TradingDay>, trades: &[Trade]) -> Vec<TradingDay> {
    let mut set: BTreeSet<TradingDay> = days.into_iter().collect();
    set.extend(trades.iter().map(session_of));
    set.into_iter().collect()
}

/// Trades bucketed by session in `days` order.
fn by_session<'a>(days: &[TradingDay], trades: &'a [Trade]) -> Vec<Vec<&'a Trade>> {
    let index: BTreeMap<TradingDay, usize> = days.iter().enumerate().map(|(i, d)| (*d, i)).collect();
    let mut out = vec![Vec::new(); days.len()];
    for t in trades {
        if let Some(&i) = index.get(&session_of(t)) {
            out[i].push(t);
        }
    }
    out
}

/// Mean of `gross / equity` over the exposure samples that have an equity point at the same time.
fn mean_exposure(exposure: &[(Ts, Money)], equity: &[(Ts, Money)]) -> f64 {
    let eq: BTreeMap<Ts, Money> = equity.iter().copied().collect();
    let ratios: Vec<f64> = exposure
        .iter()
        .filter_map(|(ts, g)| {
            eq.get(ts)
                .filter(|e| **e > Money::ZERO)
                .map(|e| g.abs().dollars() / e.dollars())
        })
        .collect();
    mean(&ratios).unwrap_or(0.0)
}

/// The run summary of docs/11 §3 from the closed trades, the session-close equity `E_1..E_D`, the
/// 5-minute equity series and the run counters. `seed` seeds the expectancy bootstrap.
pub fn summarize(
    trades: &[Trade],
    equity_daily: &[(TradingDay, Money)],
    equity_intraday: &[(Ts, Money)],
    counts: &RunCounts,
    seed: u64,
) -> EvalSummary {
    let days = session_days(equity_daily.iter().map(|(d, _)| *d), trades);
    let per_session = by_session(&days, trades);
    let shadow = Some(&counts.shadow);
    let overall = stats_over("all", &per_session, seed, shadow);

    let start = counts.start_equity;
    let equity = equity_daily.last().map_or(start, |(_, e)| *e);
    let net_return = if start > Money::ZERO {
        equity.dollars() / start.dollars() - 1.0
    } else {
        0.0
    };
    let returns = daily_returns(start, equity_daily);
    let enough = overall.trades >= MIN_TRADES;
    let sessions = equity_daily.len() as u32;

    let mean_equity = if equity_daily.is_empty() {
        start.dollars()
    } else {
        equity_daily.iter().map(|(_, e)| e.dollars()).sum::<f64>() / equity_daily.len() as f64
    };
    let turnover = if mean_equity > 0.0 {
        counts.buy_notional.dollars() / mean_equity
    } else {
        0.0
    };
    let fill_rate = (counts.entry_qty_submitted > 0)
        .then(|| counts.entry_qty_filled as f64 / counts.entry_qty_submitted as f64);
    let abs_gross: f64 = trades.iter().map(|t| t.gross.abs().dollars()).sum();
    let cost_share =
        (abs_gross > 0.0).then(|| (counts.spread_impact_cost.dollars() + overall.fees.dollars()) / abs_gross);

    EvalSummary {
        as_of: counts.as_of,
        synthetic: true,
        sessions,
        start_equity: start,
        equity,
        net_return,
        max_drawdown: max_drawdown(std::iter::once(start).chain(equity_daily.iter().map(|(_, e)| *e))),
        max_drawdown_intraday: max_drawdown(
            std::iter::once(start).chain(equity_intraday.iter().map(|(_, e)| *e)),
        ),
        sharpe: if enough { sharpe(&returns) } else { None },
        sortino: if enough { sortino(&returns) } else { None },
        psr: if enough { psr(&returns, 0.0) } else { None },
        sharpe_note: format!("daily returns, {} sessions, risk-free rate 0", returns.len()),
        exposure: mean_exposure(&counts.gross_exposure, equity_intraday),
        turnover,
        fill_rate,
        cost_share,
        plans_proposed: counts.plans_proposed,
        plans_funded: counts.plans_funded,
        plans_entered: counts.plans_entered,
        abstentions: counts
            .abstentions
            .iter()
            .map(|(code, count)| AbstainCount {
                code: *code,
                count: *count,
            })
            .collect(),
        rejections: counts
            .rejections
            .iter()
            .map(|(code, count)| RiskCodeCount {
                code: *code,
                count: *count,
            })
            .collect(),
        overall,
    }
}

/// Statistics per group value from trades tagged with their session index (`n` sessions in all).
pub(crate) fn groups_indexed(
    items: &[(usize, TradingDay, &Trade)],
    n: usize,
    by: GroupBy,
    seed: u64,
) -> Vec<GroupStats> {
    let mut buckets: BTreeMap<String, Vec<Vec<&Trade>>> = BTreeMap::new();
    for &(i, day, t) in items {
        let v = buckets
            .entry(by.key_of(t, day))
            .or_insert_with(|| vec![Vec::new(); n]);
        if let Some(s) = v.get_mut(i) {
            s.push(t);
        }
    }
    buckets
        .iter()
        .map(|(key, per_session)| stats_over(key, per_session, seed, None))
        .collect()
}

/// Statistics of each group of trades under `by`, ordered by group value.
///
/// `sessions` lists the run's sessions (exit days of trades are added); the expectancy interval of
/// each group resamples those sessions. Target rate and mean `p_target` come from the trades.
pub fn groups(trades: &[Trade], by: GroupBy, sessions: &[TradingDay], seed: u64) -> Vec<GroupStats> {
    let days = session_days(sessions.iter().copied(), trades);
    let index: BTreeMap<TradingDay, usize> = days.iter().enumerate().map(|(i, d)| (*d, i)).collect();
    let items: Vec<(usize, TradingDay, &Trade)> = trades
        .iter()
        .filter_map(|t| {
            let d = session_of(t);
            index.get(&d).map(|&i| (i, d, t))
        })
        .collect();
    groups_indexed(&items, days.len(), by, seed)
}
