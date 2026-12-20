/**
 * Truth report (docs/11 §5): inference scored against the generator's hidden labels, as rows that always show the
 * baseline beside the score and say plainly which way is better.
 */
import { codeText, int, num, pct } from '../../lib/format.ts';
import type { Confusion, TruthReport } from '../../lib/types.ts';

export interface VsRow {
  label: string;
  value: string;
  baseline: string;
  baselineName: string;
  verdict: 'better' | 'worse' | 'equal' | 'n/a';
}

const verdict = (v: number, b: number, lowerBetter: boolean): VsRow['verdict'] => {
  if (!Number.isFinite(v) || !Number.isFinite(b)) return 'n/a';
  if (Math.abs(v - b) < 1e-9) return 'equal';
  return (lowerBetter ? v < b : v > b) ? 'better' : 'worse';
};

export const VERDICT_TEXT: Record<VsRow['verdict'], string> = {
  better: '✓ better than baseline',
  worse: '✕ worse than baseline',
  equal: '· equal to baseline',
  'n/a': '—',
};

/** Regime, episode and volatility scores against their baselines. */
export function scoreRows(t: TruthReport): VsRow[] {
  return [
    {
      label: 'Regime accuracy',
      value: pct(t.regime_accuracy),
      baseline: pct(t.regime_persistence_accuracy),
      baselineName: 'same as yesterday',
      verdict: verdict(t.regime_accuracy, t.regime_persistence_accuracy, false),
    },
    {
      label: 'Regime log loss',
      value: num(t.regime_log_loss, 3),
      baseline: num(t.regime_log_loss_uniform, 3),
      baselineName: 'uniform',
      verdict: verdict(t.regime_log_loss, t.regime_log_loss_uniform, true),
    },
    {
      label: 'Episode log loss',
      value: num(t.episode_log_loss, 3),
      baseline: num(t.episode_log_loss_freq, 3),
      baselineName: 'class frequency',
      verdict: verdict(t.episode_log_loss, t.episode_log_loss_freq, true),
    },
  ];
}

export interface ConfusionView {
  labels: string[];
  rows: { truth: string; cells: { n: number; share: string; diagonal: boolean }[]; total: number }[];
  colTotals: number[];
  total: number;
  accuracy: number | null;
}

/** The confusion matrix with row totals and each cell's share of its row (rows are the truth). */
export function confusionView(c: Confusion): ConfusionView {
  const labels = c.labels.map(codeText);
  const rows = c.counts.map((r, i) => {
    const total = r.reduce((a, b) => a + b, 0);
    return {
      truth: labels[i] ?? '?',
      total,
      cells: r.map((n, j) => ({ n, share: total ? pct(n / total, 0) : '—', diagonal: i === j })),
    };
  });
  const colTotals = labels.map((_, j) => c.counts.reduce((a, r) => a + (r[j] ?? 0), 0));
  const total = rows.reduce((a, r) => a + r.total, 0);
  const diag = c.counts.reduce((a, r, i) => a + (r[i] ?? 0), 0);
  return { labels, rows, colTotals, total, accuracy: total ? diag / total : null };
}

/** Day-type posterior at each time against both baselines (lower log loss is better). */
export function dayTypeRows(t: TruthReport) {
  return t.day_type.map((d) => ({
    at: `${d.at} ET`,
    n: int(d.n),
    logLoss: num(d.log_loss, 3),
    uniform: num(d.log_loss_uniform, 3),
    freq: num(d.log_loss_freq, 3),
    top1: pct(d.top1),
    beatsBoth: d.log_loss < d.log_loss_uniform && d.log_loss < d.log_loss_freq,
  }));
}

/** Truth is scored after a session closes; with none closed there is nothing to show. */
export const hasTruth = (t: TruthReport | undefined) => !!t && t.sessions > 0;
