//! Hand-computed cases for the run metrics of docs/11 §3 (empty set, one trade, all wins, all losses,
//! a mixed run with equity series and counters) and for `groups`.
#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::many_single_char_names)]

mod common;

use artha_core::calendar::et_instant;
use artha_core::money::Money;
use artha_core::plan::AbstainCode;
use artha_core::risk::RiskCode;
use artha_core::time::{TradingDay, Ts};
use artha_core::trade::Trade;
use artha_eval::{GroupBy, MIN_TRADES, RunCounts, ShadowTally, groups, max_drawdown, summarize};
use common::{day, trade_on, trade_strategy};

const START: f64 = 100_000.0;

fn counts() -> RunCounts {
    RunCounts::new(Ts::from_millis(1_736_000_000_000), Money::from_dollars(START))
}

fn close(eps: f64) -> f64 {
    (eps - 1.0).abs()
}

#[test]
fn empty_set() {
    let s = summarize(&[], &[], &[], &counts(), 1);
    let g = &s.overall;
    assert_eq!((g.trades, g.wins), (0, 0));
    assert_eq!(g.net, Money::ZERO);
    assert!(g.win_rate.is_none() && g.expectancy_r.is_none() && g.expectancy_ci.is_none());
    assert!(g.profit_factor.is_none() && g.tail_r.is_none() && g.median_hold_min.is_none());
    assert_eq!(s.sessions, 0);
    assert_eq!(s.equity, Money::from_dollars(START));
    assert_eq!(s.net_return, 0.0);
    assert_eq!((s.max_drawdown, s.max_drawdown_intraday), (0.0, 0.0));
    assert!(s.sharpe.is_none() && s.sortino.is_none() && s.psr.is_none());
    assert!(s.fill_rate.is_none() && s.cost_share.is_none());
    assert_eq!((s.exposure, s.turnover), (0.0, 0.0));
    assert!(s.synthetic);
    assert_eq!(s.sharpe_note, "daily returns, 0 sessions, risk-free rate 0");
}

#[test]
fn one_trade_reports_totals_but_no_ratios() {
    let t = trade_on(day(0), 50.0, 0.5, 42);
    let s = summarize(
        &[t],
        &[(day(0), Money::from_dollars(START + 50.0))],
        &[],
        &counts(),
        1,
    );
    let g = &s.overall;
    assert_eq!((g.trades, g.wins), (1, 1));
    assert_eq!(g.net, Money::from_dollars(50.0));
    assert_eq!(g.gross, Money::from_dollars(51.0));
    assert_eq!(g.fees, Money::from_dollars(1.0));
    assert!(
        g.win_rate.is_none() && g.expectancy_r.is_none() && g.payoff.is_none() && g.target_rate.is_none()
    );
    assert_eq!(g.median_hold_min, Some(42.0));
    assert_eq!((g.slip_entry_bps, g.slip_exit_bps), (Some(4.0), Some(2.0)));
    assert_eq!(g.mean_p_target, Some(0.5));
    assert!((s.net_return - 0.0005).abs() < 1e-12);
    assert_eq!(s.cost_share, Some(1.0 / 51.0));
}

fn n_trades(n: usize, net: f64, r: f64) -> Vec<Trade> {
    (0..n).map(|i| trade_on(day(i % 15), net, r, 30)).collect()
}

#[test]
fn all_wins() {
    let trades = n_trades(30, 100.0, 1.0);
    let s = summarize(&trades, &[], &[], &counts(), 1);
    let g = &s.overall;
    assert_eq!((g.trades, g.wins), (30, 30));
    assert_eq!(g.win_rate, Some(1.0));
    assert_eq!(g.expectancy_r, Some(1.0));
    assert_eq!(g.avg_win_r, Some(1.0));
    assert!(g.avg_loss_r.is_none(), "no losers");
    assert!(
        g.payoff.is_none() && g.profit_factor.is_none(),
        "undefined without a loss"
    );
    assert_eq!(g.tail_r, Some(1.0));
    assert_eq!(g.target_rate, Some(1.0));
    assert_eq!(g.net, Money::from_dollars(3_000.0));
    let ci = g.expectancy_ci.unwrap();
    assert!((ci.lo - 1.0).abs() < 1e-12 && (ci.hi - 1.0).abs() < 1e-12);
}

#[test]
fn all_losses() {
    let trades = n_trades(30, -100.0, -1.0);
    let g = summarize(&trades, &[], &[], &counts(), 1).overall;
    assert_eq!((g.trades, g.wins), (30, 0));
    assert_eq!(g.win_rate, Some(0.0));
    assert_eq!(g.expectancy_r, Some(-1.0));
    assert!(g.avg_win_r.is_none());
    assert_eq!(g.avg_loss_r, Some(-1.0));
    assert!(g.payoff.is_none());
    assert_eq!(g.profit_factor, Some(0.0));
    assert_eq!(g.tail_r, Some(-1.0));
    assert_eq!(g.target_rate, Some(0.0));
}

#[test]
fn twenty_nine_trades_is_below_the_minimum() {
    let trades = n_trades(29, 100.0, 1.0);
    let g = summarize(&trades, &[], &[], &counts(), 1).overall;
    assert_eq!(MIN_TRADES, 30);
    assert!(g.win_rate.is_none() && g.expectancy_r.is_none() && g.tail_r.is_none());
}

/// 20 sessions, two trades each: two +2 R ($200) trades on even sessions, two −1 R (−$100) on odd
/// ones; hold times 1..=40 minutes.
fn mixed_trades() -> Vec<Trade> {
    (0..40)
        .map(|k| {
            let win = (k / 2) % 2 == 0;
            trade_on(
                day(k / 2),
                if win { 200.0 } else { -100.0 },
                if win { 2.0 } else { -1.0 },
                k as u32 + 1,
            )
        })
        .collect()
}

const CLOSES_K: [f64; 20] = [
    101.0, 100.0, 102.0, 99.0, 103.0, 104.0, 102.0, 105.0, 106.0, 104.0, 107.0, 108.0, 107.0, 109.0, 110.0,
    108.0, 111.0, 112.0, 111.0, 113.0,
];

fn closes() -> Vec<(TradingDay, Money)> {
    CLOSES_K
        .iter()
        .enumerate()
        .map(|(i, k)| (day(i), Money::from_dollars(k * 1_000.0)))
        .collect()
}

#[test]
fn mixed_run_by_hand() {
    let trades = mixed_trades();
    let d0 = day(0);
    let (t1, t2, t3, t4) = (
        et_instant(d0, 10, 0),
        et_instant(d0, 10, 5),
        et_instant(d0, 10, 10),
        et_instant(d0, 10, 15),
    );
    let intraday = vec![
        (t1, Money::from_dollars(100_500.0)),
        (t2, Money::from_dollars(98_000.0)),
        (t3, Money::from_dollars(101_000.0)),
    ];
    let mut c = counts();
    c.plans_proposed = 60;
    c.plans_funded = 45;
    c.plans_entered = 40;
    c.record_abstention(AbstainCode::NoSetup);
    c.record_abstention(AbstainCode::NoSetup);
    c.record_abstention(AbstainCode::NotWarm);
    c.record_rejection(RiskCode::SpreadWide);
    c.entry_qty_submitted = 1_000;
    c.entry_qty_filled = 900;
    c.spread_impact_cost = Money::from_dollars(40.0);
    c.buy_notional = Money::from_dollars(1_000_000.0);
    c.gross_exposure = vec![
        (t1, Money::from_dollars(50_250.0)),
        (t2, Money::from_dollars(49_000.0)),
        (t4, Money::from_dollars(1_000.0)), // no equity point at t4: ignored
    ];
    let s = summarize(&trades, &closes(), &intraday, &c, 11);
    let g = &s.overall;

    // Trade statistics.
    assert_eq!((g.trades, g.wins), (40, 20));
    assert_eq!(g.net, Money::from_dollars(2_000.0));
    assert_eq!(g.gross, Money::from_dollars(2_040.0));
    assert_eq!(g.fees, Money::from_dollars(40.0));
    assert_eq!(g.win_rate, Some(0.5));
    assert_eq!(g.expectancy_r, Some(0.5));
    assert_eq!((g.avg_win_r, g.avg_loss_r), (Some(2.0), Some(-1.0)));
    assert_eq!(g.payoff, Some(2.0));
    assert_eq!(g.profit_factor, Some(4_000.0 / 2_000.0));
    assert_eq!(g.tail_r, Some(-1.0)); // worst ceil(0.05·40) = 2 results
    assert_eq!(g.median_hold_min, Some(20.5));
    let ci = g.expectancy_ci.unwrap();
    assert!(ci.lo <= 0.5 && 0.5 <= ci.hi && ci.lo < ci.hi, "{ci:?}");

    // Equity: max drawdown 1 − 99/102; intraday 1 − 98 000/100 500; net return 13%.
    assert!((s.max_drawdown - (1.0 - 99.0 / 102.0)).abs() < 1e-12);
    assert!((s.max_drawdown_intraday - (1.0 - 98_000.0 / 100_500.0)).abs() < 1e-12);
    assert!((s.net_return - 0.13).abs() < 1e-12);
    assert_eq!(s.equity, Money::from_dollars(113_000.0));
    assert_eq!(s.sessions, 20);

    // Sharpe and Sortino from the returns written out here.
    let mut prev = 100.0;
    let rets: Vec<f64> = CLOSES_K
        .iter()
        .map(|&k| {
            let r = k / prev - 1.0;
            prev = k;
            r
        })
        .collect();
    let m = rets.iter().sum::<f64>() / 20.0;
    let sd = (rets.iter().map(|r| (r - m).powi(2)).sum::<f64>() / 19.0).sqrt();
    let dd = (rets.iter().map(|r| r.min(0.0).powi(2)).sum::<f64>() / 20.0).sqrt();
    assert!(close(s.sharpe.unwrap() / (m / sd * 252f64.sqrt())) < 1e-12);
    assert!(close(s.sortino.unwrap() / (m / dd * 252f64.sqrt())) < 1e-12);
    let p = s.psr.unwrap();
    assert!(p > 0.5 && p < 1.0);
    assert_eq!(s.sharpe_note, "daily returns, 20 sessions, risk-free rate 0");

    // Exposure, turnover, fills, costs, plan counts.
    assert!((s.exposure - 0.5).abs() < 1e-12);
    let mean_eq = CLOSES_K.iter().sum::<f64>() * 1_000.0 / 20.0;
    assert!((s.turnover - 1_000_000.0 / mean_eq).abs() < 1e-12);
    assert_eq!(s.fill_rate, Some(0.9));
    // Σ|gross| = 20·201 + 20·99 = 6 000; costs = 40 spread/impact + 40 fees.
    assert!((s.cost_share.unwrap() - 80.0 / 6_000.0).abs() < 1e-12);
    assert_eq!((s.plans_proposed, s.plans_funded, s.plans_entered), (60, 45, 40));
    assert_eq!(s.abstentions.len(), 2);
    assert_eq!(
        (s.abstentions[0].code, s.abstentions[0].count),
        (AbstainCode::NotWarm, 1)
    );
    assert_eq!(
        (s.abstentions[1].code, s.abstentions[1].count),
        (AbstainCode::NoSetup, 2)
    );
    assert_eq!(
        (s.rejections[0].code, s.rejections[0].count),
        (RiskCode::SpreadWide, 1)
    );
    // Without a shadow tally, target figures come from the trades.
    assert_eq!(g.target_rate, Some(0.5));
    assert_eq!(g.mean_p_target, Some(0.5));
}

#[test]
fn shadow_tally_drives_target_accuracy() {
    let mut c = counts();
    c.shadow = ShadowTally {
        entered: 40,
        target: 10,
        p_target_sum: 22.0,
    };
    let g = summarize(&mixed_trades(), &closes(), &[], &c, 1).overall;
    assert_eq!(g.target_rate, Some(0.25));
    assert_eq!(g.mean_p_target, Some(0.55));
}

#[test]
fn summary_is_deterministic_for_a_seed() {
    let a = summarize(&mixed_trades(), &closes(), &[], &counts(), 5);
    let b = summarize(&mixed_trades(), &closes(), &[], &counts(), 5);
    assert_eq!(a, b);
}

#[test]
fn drawdown_of_a_path() {
    let m = |x: f64| Money::from_dollars(x);
    assert!((max_drawdown([m(100.0), m(110.0), m(99.0), m(120.0), m(108.0)]) - 0.1).abs() < 1e-12);
    assert_eq!(max_drawdown([m(100.0), m(101.0)]), 0.0);
    assert_eq!(max_drawdown(std::iter::empty()), 0.0);
}

#[test]
fn groups_split_and_order_by_key() {
    let mut trades = Vec::new();
    for i in 0..30 {
        trades.push(trade_strategy(day(i % 12), 100.0, 1.0, "vwap_reclaim"));
    }
    for i in 0..5 {
        trades.push(trade_strategy(day(i), -50.0, -0.5, "orb_long"));
    }
    let sessions: Vec<TradingDay> = (0..12).map(day).collect();
    let g = groups(&trades, GroupBy::Strategy, &sessions, 3);
    assert_eq!(g.len(), 2);
    assert_eq!(g[0].key, "orb_long");
    assert_eq!(g[0].trades, 5);
    assert_eq!(g[0].net, Money::from_dollars(-250.0));
    assert!(g[0].expectancy_r.is_none(), "5 trades is below the minimum");
    assert_eq!(g[1].key, "vwap_reclaim");
    assert_eq!(g[1].expectancy_r, Some(1.0));
    assert!(g[1].expectancy_ci.is_some());

    let by_exit = groups(&trades, GroupBy::ExitReason, &sessions, 3);
    let keys: Vec<&str> = by_exit.iter().map(|g| g.key.as_str()).collect();
    assert_eq!(keys, ["stop", "target"]);

    let by_session = groups(&trades, GroupBy::Session, &sessions, 3);
    assert_eq!(by_session.len(), 12);
    assert_eq!(by_session[0].key, "2025-01-06");
    assert_eq!(by_session.iter().map(|g| g.trades).sum::<u32>(), 35);

    assert_eq!(groups(&[], GroupBy::Bucket, &sessions, 3).len(), 0);
}
