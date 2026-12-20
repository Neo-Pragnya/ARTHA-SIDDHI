/**
 * How a plan's probability was calibrated (docs/07 §6, WP-44): the raw model probability against the one used, the
 * map's status and case count, the level correction carried as evidence while a playbook's own map has fewer than 20
 * cases (`calibration.level_delta`, `level_weight`, `level_n`: p = p_raw + w0·δ0), the playbook offset of the run's
 * calibration report (`offset_delta`, `offset_weight`), and P(entry) when the conditional entry model produced the
 * estimate (`outcome.p_entry`; null under the immediate model).
 */
import { CALIBRATION_LABEL, int, num } from '../../lib/format.ts';
import type { StrategyBrier, TradePlan } from '../../lib/types.ts';

export interface CalibrationFact {
  label: string;
  value: string;
  note?: string;
}

const signed = (x: number, d: number) => (x > 0 ? `+${num(x, d)}` : num(x, d));

export function calibrationFacts(
  plan: Pick<TradePlan, 'outcome' | 'evidence'>,
  offset: Pick<StrategyBrier, 'offset_delta' | 'offset_weight' | 'n'> | null,
): CalibrationFact[] {
  const p = plan.outcome.p_target;
  const ev = (k: string) => plan.evidence.find((e) => e.key === k)?.value ?? null;
  const out: CalibrationFact[] = [
    {
      label: 'P(target) raw → used',
      value: `${num(p.raw, 2)} → ${num(p.p, 2)}`,
      note: `${CALIBRATION_LABEL[p.status]} · n=${int(p.n)}`,
    },
  ];
  const delta = ev('calibration.level_delta');
  const weight = ev('calibration.level_weight');
  if (delta !== null && weight !== null) {
    const n = ev('calibration.level_n');
    out.push({
      label: 'Level correction',
      value: `${signed(weight * delta, 3)} (w0 ${num(weight, 2)} × δ0 ${signed(delta, 3)})`,
      note: `pooled map of ${n === null ? '—' : int(n)} cases, used while this playbook has fewer than 20`,
    });
  }
  if (offset && (offset.offset_weight ?? 0) > 0)
    out.push({
      label: 'Playbook offset',
      value: `${signed((offset.offset_weight ?? 0) * (offset.offset_delta ?? 0), 3)} (w ${num(offset.offset_weight ?? 0, 2)} × δ ${signed(offset.offset_delta ?? 0, 3)})`,
      note: `the run's calibration report now, from ${int(offset.n)} resolved cases of this playbook`,
    });
  if (plan.outcome.p_entry !== null)
    out.push({
      label: 'P(entry)',
      value: num(plan.outcome.p_entry, 2),
      note: 'conditional entry model: P(target), P(stop) and R are given entry',
    });
  return out;
}
