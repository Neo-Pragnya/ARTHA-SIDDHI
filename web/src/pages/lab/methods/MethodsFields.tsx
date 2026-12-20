/**
 * The overrides and the sweep grid of the backtest form (WP-46 §6): key and value rows like `artha backtest --set`,
 * and key and values rows like `--sweep`, each key checked against `GET /config/keys` (its default shown as the
 * placeholder) with the nearest keys offered for a typo. A datalist suggests every key.
 */
import { useId } from 'react';
import type { ConfigKey } from '../../../lib/types.ts';
import { Button, Field } from '../../../ui/kit.tsx';
import { defaultOf, type MethodErrors, type OverrideRow, type SweepRow } from './model.ts';

const show = (v: unknown) => (v === undefined ? '' : typeof v === 'string' ? v : JSON.stringify(v));

export function MethodsFields({
  keys,
  overrides,
  sweeps,
  errors,
  points,
  onOverrides,
  onSweeps,
}: {
  keys: readonly ConfigKey[];
  overrides: OverrideRow[];
  sweeps: SweepRow[];
  errors: MethodErrors | null;
  points: number;
  onOverrides: (rows: OverrideRow[]) => void;
  onSweeps: (rows: SweepRow[]) => void;
}) {
  const listId = useId();
  const byKey = new Map(keys.map((k) => [k.key, k.value]));
  const def = (k: string) => {
    const d = defaultOf(k.trim(), byKey);
    return d.known ? `default ${show(d.value)}` : undefined;
  };
  return (
    <fieldset className="m-0 flex min-w-0 flex-col gap-2 border-0 p-0">
      <legend className="mb-1 text-row font-semibold">Overrides and sweep</legend>
      <datalist id={listId}>
        {keys.map((k) => (
          <option key={k.key} value={k.key} />
        ))}
      </datalist>
      <p className="m-0 text-meta text-muted">
        Overrides change one configuration key for every seed (as <code>--set key=value</code>). A sweep runs one report
        per combination of its values (as <code>--sweep key=v1,v2</code>), and every combination counts as a trial
        against the deflated Sharpe.
      </p>
      {overrides.map((r, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: rows are positional and edited in place
        <div key={i} className="flex flex-wrap items-start gap-2" data-testid="override-row">
          <Field label={`Override ${i + 1} key`} error={errors?.overrides[i]?.key}>
            <input
              list={listId}
              value={r.key}
              onChange={(e) => onOverrides(overrides.map((x, j) => (j === i ? { ...x, key: e.target.value } : x)))}
              className="w-80 mono"
              placeholder="policy.max_open_positions"
              spellCheck={false}
            />
          </Field>
          <Field label="Value" error={errors?.overrides[i]?.value} hint={def(r.key)}>
            <input
              value={r.value}
              onChange={(e) => onOverrides(overrides.map((x, j) => (j === i ? { ...x, value: e.target.value } : x)))}
              className="w-40 mono"
              spellCheck={false}
            />
          </Field>
          <div className="pt-5">
            <Button variant="ghost" onClick={() => onOverrides(overrides.filter((_, j) => j !== i))}>
              Remove override {i + 1}
            </Button>
          </div>
        </div>
      ))}
      {sweeps.map((r, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: rows are positional and edited in place
        <div key={i} className="flex flex-wrap items-start gap-2" data-testid="sweep-row">
          <Field label={`Sweep ${i + 1} key`} error={errors?.sweeps[i]?.key}>
            <input
              list={listId}
              value={r.key}
              onChange={(e) => onSweeps(sweeps.map((x, j) => (j === i ? { ...x, key: e.target.value } : x)))}
              className="w-80 mono"
              placeholder="strategies.orb_long.target_r"
              spellCheck={false}
            />
          </Field>
          <Field label="Values, comma-separated" error={errors?.sweeps[i]?.values} hint={def(r.key)}>
            <input
              value={r.values}
              onChange={(e) => onSweeps(sweeps.map((x, j) => (j === i ? { ...x, values: e.target.value } : x)))}
              className="w-56 mono"
              placeholder="1.5, 2.5"
              spellCheck={false}
            />
          </Field>
          <div className="pt-5">
            <Button variant="ghost" onClick={() => onSweeps(sweeps.filter((_, j) => j !== i))}>
              Remove sweep {i + 1}
            </Button>
          </div>
        </div>
      ))}
      <div className="flex flex-wrap items-center gap-2">
        <Button onClick={() => onOverrides([...overrides, { key: '', value: '' }])}>Add override</Button>
        <Button onClick={() => onSweeps([...sweeps, { key: '', values: '' }])}>Add sweep key</Button>
        {sweeps.length > 0 && (
          <span className="text-meta text-muted" data-testid="grid-points">
            {points} grid point{points === 1 ? '' : 's'} · at most 64
          </span>
        )}
      </div>
      {errors?.grid && (
        <p className="m-0 text-meta text-danger" role="alert">
          {errors.grid}
        </p>
      )}
    </fieldset>
  );
}
