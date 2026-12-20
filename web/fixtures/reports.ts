/**
 * Evaluation, calibration, truth and backtest reports for fixtures (shapes of docs/11 §6), computed from the fixture
 * account's trades where possible and filled with plausible constants otherwise.
 */
import { toTs } from '../src/lib/time.ts';
import type {
  BacktestReport,
  CalibrationReport,
  EvalSummary,
  GroupStats,
  ReliabilityBin,
  Trade,
  TruthReport,
} from '../src/lib/types.ts';
import type { FixtureSession } from './session.ts';

const r2 = (x: number) => Math.round(x * 100) / 100;

export function stats(key: string, trades: readonly Trade[]): GroupStats {
  const n = trades.length;
  const wins = trades.filter((t) => t.net > 0);
  const losses = trades.filter((t) => t.net <= 0);
  const sum = (xs: readonly Trade[], f: (t: Trade) => number) => xs.reduce((a, t) => a + f(t), 0);
  const mean = (xs: readonly Trade[], f: (t: Trade) => number) => (xs.length ? sum(xs, f) / xs.length : null);
  const exp = mean(trades, (t) => t.r);
  const grossWin = sum(wins, (t) => t.net);
  const grossLoss = -sum(losses, (t) => t.net);
  return {
    key,
    trades: n,
    wins: wins.length,
    net: r2(sum(trades, (t) => t.net)),
    gross: r2(sum(trades, (t) => t.gross)),
    fees: r2(sum(trades, (t) => t.fees)),
    win_rate: n ? wins.length / n : null,
    expectancy_r: exp,
    expectancy_ci: exp === null || n < 2 ? null : { lo: exp - 1.2 / Math.sqrt(n), hi: exp + 1.2 / Math.sqrt(n) },
    avg_win_r: mean(wins, (t) => t.r),
    avg_loss_r: mean(losses, (t) => t.r),
    payoff:
      wins.length && losses.length ? (mean(wins, (t) => t.r) ?? 0) / Math.abs(mean(losses, (t) => t.r) ?? 1) : null,
    profit_factor: grossLoss > 0 ? grossWin / grossLoss : null,
    tail_r: n ? Math.min(...trades.map((t) => t.r)) : null,
    median_hold_min: n ? [...trades].sort((a, b) => a.hold_min - b.hold_min)[Math.floor(n / 2)]!.hold_min : null,
    slip_entry_bps: mean(trades, (t) => t.slip_entry_bps),
    slip_exit_bps: mean(trades, (t) => t.slip_exit_bps),
    target_rate: n ? trades.filter((t) => t.hit_target).length / n : null,
    mean_p_target: mean(trades, (t) => t.p_target ?? 0),
  };
}

export function evalSummary(s: FixtureSession): EvalSummary {
  const a = s.account;
  const snap = a.snapshot();
  const overall = stats('all', a.trades);
  return {
    as_of: toTs(s.market.now),
    synthetic: true,
    sessions: s.sessionsDone,
    start_equity: 100_000,
    equity: snap.equity,
    net_return: snap.equity / 100_000 - 1,
    overall,
    max_drawdown: snap.drawdown,
    max_drawdown_intraday: snap.drawdown,
    sharpe: a.trades.length >= 30 ? 0.9 : null,
    sortino: a.trades.length >= 30 ? 1.2 : null,
    psr: a.trades.length >= 30 ? 0.62 : null,
    sharpe_note: 'Fewer than 30 trades: ratios are not shown.',
    exposure: snap.gross_exposure / Math.max(1, snap.equity),
    turnover: 0.4,
    fill_rate: a.plans.length ? a.trades.length / a.plans.length : null,
    cost_share: 0.08,
    plans_proposed: a.plans.length,
    plans_funded: [...a.allocations.values()].filter((x) => x.qty > 0).length,
    plans_entered: a.fills.length,
    abstentions: [
      { code: 'no_setup', count: a.abstentions.filter((x) => x.code === 'no_setup').length },
      { code: 'negative_edge', count: a.abstentions.filter((x) => x.code === 'negative_edge').length },
    ],
    rejections: [
      {
        code: 'spread_wide',
        count: a.decisions.filter((d) => d.checks.some((c) => c.code === 'spread_wide' && !c.passed)).length,
      },
      {
        code: 'max_open_positions',
        count: a.decisions.filter((d) => d.checks.some((c) => c.code === 'max_open_positions' && !c.passed)).length,
      },
    ],
  };
}

export function groupStats(s: FixtureSession, by: string): GroupStats[] {
  const key = (t: Trade): string =>
    by === 'bucket'
      ? t.bucket
      : by === 'regime'
        ? t.regime
        : by === 'thesis'
          ? (t.thesis ?? 'none')
          : by === 'exit_reason'
            ? t.exit_reason
            : by === 'day'
              ? t.exit_ts.slice(0, 10)
              : (t.strategy?.id ?? 'manual');
  const groups = new Map<string, Trade[]>();
  for (const t of s.account.trades) groups.set(key(t), [...(groups.get(key(t)) ?? []), t]);
  return [stats('all', s.account.trades), ...[...groups.entries()].sort().map(([k, ts]) => stats(k, ts))];
}

export function reliabilityBins(): ReliabilityBin[] {
  const counts = [4, 18, 41, 66, 52, 23, 8, 0, 0, 0];
  return counts.map((n, i) => {
    const stated = i / 10 + 0.05;
    const observed = Math.min(1, Math.max(0, stated + (i % 2 ? 0.04 : -0.03)));
    return {
      lo: i / 10,
      hi: (i + 1) / 10,
      n,
      mean_stated: stated,
      observed,
      ci: { lo: Math.max(0, observed - 0.1), hi: Math.min(1, observed + 0.1) },
    };
  });
}

export function calibrationReport(_s: FixtureSession): CalibrationReport {
  return {
    n: 212,
    from_burn_in: 19,
    from_shadow: 64,
    base_rate: 0.41,
    brier: 0.221,
    brier_baseline: 0.242,
    brier_skill: 0.087,
    log_loss: 0.634,
    log_loss_baseline: 0.677,
    ece: 0.034,
    bins: reliabilityBins(),
    by_strategy: [
      { id: 'orb_long', n: 120, brier: 0.215, brier_baseline: 0.24, offset_delta: 0.03, offset_weight: 120 / 170 },
      {
        id: 'vwap_pullback_long',
        n: 92,
        brier: 0.229,
        brier_baseline: 0.244,
        offset_delta: -0.03,
        offset_weight: 92 / 142,
      },
    ],
    status_counts: [
      { status: 'calibrated', count: 140 },
      { status: 'shrunk', count: 52 },
      { status: 'uncalibrated', count: 20 },
    ],
  };
}

export function truthReport(s: FixtureSession): TruthReport {
  const labels = ['spike_fade', 'trend_up', 'plunge_recover', 'trend_down', 'range'] as const;
  return {
    sessions: s.sessionsDone,
    day_type_first_confident: {
      by_checkpoint: [
        { at: '10:00', count: 23 },
        { at: '11:00', count: 26 },
        { at: '13:00', count: 18 },
        { at: '15:00', count: 14 },
      ],
      never: 66,
    },
    regime_accuracy: 0.71,
    regime_log_loss: 0.82,
    regime_log_loss_uniform: 1.386,
    regime_log_loss_climatology: 1.13,
    regime_accuracy_climatology: 0.43,
    regime_brier: 0.71,
    regime_brier_uniform: 0.75,
    regime_brier_climatology: 0.64,
    regime_persistence_accuracy: 0.66,
    regime_mean_delay: 2.4,
    labeller: {
      labels: [...labels],
      counts: [
        [31, 3, 2, 1, 6],
        [2, 40, 1, 0, 5],
        [3, 1, 22, 2, 4],
        [1, 0, 2, 35, 6],
        [5, 6, 3, 4, 90],
      ],
    },
    labeller_accuracy: 0.79,
    day_type: ['10:00', '11:00', '13:00', '15:00'].map((at, i) => ({
      at,
      n: 200,
      log_loss: 1.4 - i * 0.15,
      log_loss_uniform: 1.609,
      log_loss_freq: 1.45,
      top1: 0.32 + i * 0.08,
      top1_climatology: 0.31,
    })),
    episode_top1: 0.41,
    episode_log_loss: 1.52,
    episode_log_loss_freq: 1.66,
    vol_corr: 0.68,
    vol_ratio: 1.04,
    vol_mape: 0.21,
    plans_by_true_day_type: [
      { strategy: 'orb_long', true_type: 'trend_up', plans: 14, entered: 9, target_rate: 0.56, mean_r: 0.41 },
      { strategy: 'orb_long', true_type: 'spike_fade', plans: 6, entered: 4, target_rate: 0.25, mean_r: -0.38 },
    ],
  };
}

export function backtestReport(s: FixtureSession): BacktestReport {
  const summary = evalSummary(s);
  const seeds = Array.from({ length: 20 }, (_, i) => ({
    seed: i + 1,
    run_id: `run_bt${String(i + 1).padStart(10, '0')}`,
    summary: { ...summary, net_return: 0.004 * Math.sin(i * 1.7) + 0.002 },
    output_hash: `hash${i}`,
  }));
  return {
    report_id: 'bt_fixture01',
    label: 'Fixture backtest',
    config_hash: 'f3b1c0de9a7e44b2a1d05c6e8f9b2a7c4d3e1f0a9b8c7d6e5f4a3b2c1d0e9f8a',
    synthetic: true,
    market_model_version: 1,
    status: 'completed',
    seeds,
    net_return: { median: 0.0021, p05: -0.0035, p95: 0.0062 },
    expectancy_r: { median: 0.06, p05: -0.08, p95: 0.19 },
    sharpe: { median: 0.7, p05: -0.6, p95: 1.9 },
    max_drawdown: { median: 0.011, p05: 0.004, p95: 0.024 },
    positive_share: 0.65,
    pooled: summary,
    groups: [{ by: 'strategy', stats: groupStats(s, 'strategy') }],
    calibration: calibrationReport(s),
    truth: truthReport(s),
    trials: 4,
    dsr: 0.41,
    notice:
      'Results on a synthetic market are statements about the code and the generator, not about any real market. Nothing here is financial advice.',
    equity_band: Array.from({ length: 20 }, (_, i) => ({
      day_index: i,
      p05: 1 - 0.0018 * Math.sqrt(i + 1),
      p50: 1 + 0.0001 * (i + 1),
      p95: 1 + 0.0031 * Math.sqrt(i + 1),
    })),
  };
}
