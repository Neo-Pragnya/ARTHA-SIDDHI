/**
 * Settings (docs/12 §6.8): how configuration values read (units by key name), which differ from the defaults, and
 * the bucket table. Pure; the page only draws.
 */
import { bps, codeText, int, money, num, pct } from '../../lib/format.ts';
import type { BucketId, BucketWindow, Policy, WallTime } from '../../lib/types.ts';

/** Keys that hold a fraction of equity (or another share) and read as percentages. */
const FRACTION =
  /(_frac$|^risk_per_trade$|^kelly_fraction$|^max_daily_loss$|^max_drawdown$|^max_open_risk$|^market_buffer$|participation$|^stress_block$|^drift_shrink$|^drift_cap$|^har_weight$|^catalyst_rate$|^pump_block_share$)/;

export const wallTime = (w: WallTime) => `${String(w[0]).padStart(2, '0')}:${String(w[1]).padStart(2, '0')} ET`;

const isWallTime = (v: unknown): v is WallTime =>
  Array.isArray(v) && v.length === 2 && v.every((x) => typeof x === 'number');

/** A configuration value with its unit, chosen from the key name. */
export function formatConfigValue(key: string, v: unknown): string {
  if (v === null || v === undefined) return '—';
  if (typeof v === 'boolean') return v ? 'yes' : 'no';
  if (isWallTime(v) && /(flat_by|start|end)$/.test(key)) return wallTime(v);
  if (Array.isArray(v))
    return v.length ? v.map((x) => (typeof x === 'string' ? codeText(x) : JSON.stringify(x))).join(', ') : 'none';
  if (typeof v === 'string') return codeText(v);
  if (typeof v !== 'number') return JSON.stringify(v);
  if (key === 'version' || key.endsWith('_version')) return `v${int(v)}`;
  if (key.endsWith('_bps')) return bps(v);
  if (key.endsWith('_s')) return `${int(v)} s`;
  if (key.endsWith('_per_min')) return `${int(v)} per min`;
  if (key.endsWith('_min') || key === 'fill_minutes') return `${int(v)} min`;
  if (key === 'min_price' || key === 'min_notional' || key === 'taf_cap') return `$${money(v, 2)}`;
  if (key === 'starting_cash') return `$${money(v)}`;
  if (FRACTION.test(key)) return pct(v, v !== 0 && Math.abs(v) < 0.01 ? 2 : 1);
  if (Number.isInteger(v)) return int(v);
  return num(v, Math.abs(v) < 0.01 ? 6 : 4).replace(/\.?0+$/, '');
}

export interface ConfigRow {
  key: string;
  label: string;
  value: string;
  /** The default's text when this value differs from it, else null. */
  changedFrom: string | null;
}

/** Scalar (and short list) fields of a config object as rows; nested objects and object arrays are skipped. */
export function configRows(obj: object, defaults?: object | null, skip: readonly string[] = []): ConfigRow[] {
  const d = (defaults ?? {}) as Record<string, unknown>;
  return Object.entries(obj as Record<string, unknown>)
    .filter(
      ([k, v]) =>
        !skip.includes(k) &&
        (v === null || typeof v !== 'object' || (Array.isArray(v) && !v.some((x) => x && typeof x === 'object'))),
    )
    .map(([k, v]) => {
      const changed = defaults && k in d && JSON.stringify(d[k]) !== JSON.stringify(v);
      return {
        key: k,
        label: codeText(k),
        value: formatConfigValue(k, v),
        changedFrom: changed ? formatConfigValue(k, d[k]) : null,
      };
    });
}

export interface BucketRow {
  id: BucketId;
  label: string;
  window: string;
  weight: string;
  enabled: boolean;
  entries: string;
  cutoff: string;
}

/** The bucket table (docs/08 §2). */
export function bucketRows(p: Policy): BucketRow[] {
  return p.buckets.map((b: BucketWindow) => ({
    id: b.id,
    label: codeText(b.id),
    window: `${wallTime(b.start).replace(' ET', '')}–${wallTime(b.end)}`,
    weight: `${int(b.weight_num)}/${int(b.weight_den)} (${pct(b.weight_den ? b.weight_num / b.weight_den : null)})`,
    enabled: b.enabled,
    entries: b.entries ? 'yes' : 'no (observe only)',
    cutoff: b.entry_cutoff_min ? `${int(b.entry_cutoff_min)} min before end` : '—',
  }));
}

/** Parameters of a strategy as `name value` pairs, sorted by name. */
export function paramRows(params: Record<string, unknown>): { key: string; value: string }[] {
  return Object.keys(params)
    .sort()
    .map((k) => ({ key: k, value: formatConfigValue(k, params[k]) }));
}
