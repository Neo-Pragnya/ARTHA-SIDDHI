/**
 * Backtest methods in fixture form (WP-46c): `GET /config/keys`, sweeps (`POST /backtests` with `sweep`, then
 * `GET /backtests/sweeps/{id}`, `409` while a point runs) and `GET /backtests/compare` (paired by seed, `422` when the
 * seeds differ unless `unpaired=true`). The numbers come from the fixture backtest reports, so they agree with the
 * report pages.
 */
import type {
  BacktestReport,
  ComparedMetric,
  Comparison,
  ConfigKey,
  SeedResult,
  SweepSummary,
} from '../src/lib/types.ts';
import { POLICY_DEFAULTS } from './builders.ts';

/** A handful of settable keys with their defaults (the engine lists 260). */
export function configKeys(): ConfigKey[] {
  const policy = Object.entries(POLICY_DEFAULTS)
    .filter(([, v]) => typeof v === 'number' || typeof v === 'boolean')
    .map(([k, v]) => ({ key: `policy.${k}`, value: v as unknown }));
  return [
    { key: 'sessions', value: 1 },
    { key: 'burn_in_sessions', value: 20 },
    { key: 'starting_cash', value: 100000 },
    { key: 'market.universe_size', value: 200 },
    { key: 'market.drift_scale', value: 1 },
    { key: 'market.halts', value: true },
    ...policy,
    { key: 'strategies.min_edge_r', value: 0.05 },
    { key: 'strategies.orb_long.enabled', value: true },
    { key: 'strategies.orb_long.params.target_r', value: 2 },
    { key: 'strategies.orb_long.params.min_rvol', value: 1.5 },
    { key: 'strategies.range_break_long.enabled', value: true },
    { key: 'strategies.range_break_long.params.target_r', value: 2 },
  ];
}

/** Every combination of the sweep's values, keys sorted, the first varying slowest (docs/04 §8a). */
export function grid(sweep: Record<string, unknown[]>): { key: string; value: unknown }[][] {
  const keys = Object.keys(sweep).sort();
  let out: { key: string; value: unknown }[][] = [[]];
  for (const k of keys) out = out.flatMap((pt) => (sweep[k] ?? []).map((v) => [...pt, { key: k, value: v }]));
  return out;
}

export interface FixtureSweep {
  id: string;
  label: string | null;
  keys: string[];
  points: { reportId: string; set: { key: string; value: unknown }[]; hash: string }[];
}

/** The sweep summary from its points' reports. */
export function sweepSummary(sw: FixtureSweep, reports: BacktestReport[], notice: string): SweepSummary {
  return {
    sweep_id: sw.id,
    label: sw.label,
    keys: sw.keys,
    notice,
    points: sw.points.map((p, i) => {
      const r = reports[i]!;
      return {
        report_id: p.reportId,
        set: p.set,
        config_hash: p.hash,
        trades: r.pooled.overall.trades,
        // Each point differs a little so the table can be sorted.
        net_median: r.net_return.median + i * 0.0011,
        expectancy_r: r.pooled.overall.expectancy_r === null ? null : r.pooled.overall.expectancy_r + i * 0.01,
        sharpe: r.sharpe ? r.sharpe.median + i * 0.05 : null,
        trials: sw.points.length + 4,
        dsr: r.dsr === null ? null : Math.max(0, r.dsr - 0.05 * sw.points.length + i * 0.02),
      };
    }),
  };
}

const METRICS: [string, (s: SeedResult) => number | null][] = [
  ['net_return', (s) => s.summary.net_return],
  ['expectancy_r', (s) => s.summary.overall.expectancy_r],
  ['max_drawdown', (s) => s.summary.max_drawdown],
  ['trades', (s) => s.summary.overall.trades],
];

/** The comparison of two reports (paired: per-seed differences; the interval is a fixed spread around the mean). */
export function comparison(a: BacktestReport, b: BacktestReport, paired: boolean): Comparison {
  const metrics: ComparedMetric[] = METRICS.map(([metric, f]) => {
    const seeds = [...new Set([...a.seeds.map((s) => s.seed), ...b.seeds.map((s) => s.seed)])].sort((x, y) => x - y);
    const per_seed = paired
      ? seeds.map((seed) => {
          const va = a.seeds.find((s) => s.seed === seed);
          const vb = b.seeds.find((s) => s.seed === seed);
          const x = va ? f(va) : null;
          // The fixture's two reports share seed runs; B is shifted so the comparison has something to show.
          const y = vb ? (f(vb) === null ? null : (f(vb) as number) * 1.1 + (metric === 'trades' ? 1 : 0)) : null;
          return { seed, a: x, b: y, diff: x === null || y === null ? null : y - x };
        })
      : [];
    const diffs = per_seed.map((s) => s.diff).filter((d): d is number => d !== null);
    const mean = diffs.length ? diffs.reduce((p, q) => p + q, 0) / diffs.length : null;
    const sd =
      diffs.length > 1 && mean !== null
        ? Math.sqrt(diffs.reduce((p, q) => p + (q - mean) ** 2, 0) / (diffs.length - 1))
        : null;
    const half = sd === null ? null : (1.645 * sd) / Math.sqrt(diffs.length);
    return {
      metric,
      per_seed,
      mean_diff: mean,
      lo: mean === null || half === null ? null : mean - half,
      hi: mean === null || half === null ? null : mean + half,
      n: diffs.length,
    };
  });
  return { report_a: a.report_id, report_b: b.report_id, paired, resamples: 2000, metrics, notice: a.notice };
}
