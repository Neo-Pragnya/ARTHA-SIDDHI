/**
 * "New paper run" (docs/12 §6.7): seed, sessions, starting cash, universe size, label, burn-in sessions, the
 * exercise preset, the market preset (with the null-market notice) and policy overrides, shown as a diff against `GET /config/defaults`. Submitting creates the run (it becomes the active run) and opens the Desk.
 */
import { type FormEvent, useRef, useState } from 'react';
import { useNavigate } from 'react-router';
import { ApiError } from '../../lib/api.ts';
import { codeText } from '../../lib/format.ts';
import type { ConfigDefaults } from '../../lib/types.ts';
import { Button, Card, ErrorBox, Field, focusFirstInvalid, Skeleton } from '../../ui/kit.tsx';
import { MarketPresetField, NullMarketNote } from './MarketPresetField.tsx';
import {
  type DraftErrors,
  emptyDraft,
  overridesDiff,
  type PolicyKey,
  PRESET_HELP,
  type PresetChoice,
  policyFields,
  type RunDraft,
  validateDraft,
  valueText,
} from './model.ts';
import { useCreateRun, useDefaults } from './queries.ts';

function Form({ defaults, onCancel }: { defaults: ConfigDefaults; onCancel: () => void }) {
  const [d, setD] = useState<RunDraft>(() => emptyDraft(defaults));
  const [errors, setErrors] = useState<DraftErrors>({});
  const [showAll, setShowAll] = useState(false);
  const formRef = useRef<HTMLFormElement>(null);
  const create = useCreateRun();
  const navigate = useNavigate();
  const diff = overridesDiff(d, defaults);
  const fields = policyFields(defaults.policy);
  const shown = showAll ? fields : fields.filter((f) => d.policy[f.key] !== undefined);
  const set = (k: keyof Omit<RunDraft, 'policy' | 'preset'>) => (e: { target: { value: string } }) =>
    setD((x) => ({ ...x, [k]: e.target.value }));
  const setPolicy = (k: PolicyKey, v: string | undefined) =>
    setD((x) => {
      const policy = { ...x.policy };
      if (v === undefined) delete policy[k];
      else policy[k] = v;
      return { ...x, policy };
    });

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const r = validateDraft(d, defaults);
    setErrors(r.errors);
    if (!r.body) {
      requestAnimationFrame(() => focusFirstInvalid(formRef.current));
      return;
    }
    create.mutate(r.body, { onSuccess: () => navigate('/') });
  };

  return (
    <form ref={formRef} onSubmit={submit} noValidate className="flex min-w-0 flex-col gap-3" aria-label="New paper run">
      <div className="grid gap-3 sm:grid-cols-3 xl:grid-cols-5">
        <Field label="Seed" error={errors.seed} hint="Same seed, same market">
          <input inputMode="numeric" value={d.seed} onChange={set('seed')} />
        </Field>
        <Field label="Sessions" error={errors.sessions} hint="1–250 trading days">
          <input inputMode="numeric" value={d.sessions} onChange={set('sessions')} />
        </Field>
        <Field label="Starting cash" error={errors.startingCash} hint="Dollars, at least 1,000">
          <input inputMode="decimal" value={d.startingCash} onChange={set('startingCash')} />
        </Field>
        <Field label="Universe size" error={errors.universe} hint={`Default ${defaults.market.universe_size}`}>
          <input inputMode="numeric" value={d.universe} onChange={set('universe')} />
        </Field>
        <Field label="Label" error={errors.label} hint="Optional">
          <input value={d.label} onChange={set('label')} maxLength={120} />
        </Field>
        <Field
          label="Burn-in sessions"
          error={errors.burnIn}
          hint={`Default ${defaults.burn_in_sessions}; 0 = cold start. Learning only, never shown`}
        >
          <input inputMode="numeric" value={d.burnIn} onChange={set('burnIn')} data-testid="burn-in-input" />
        </Field>
        <Field label="Preset" hint={PRESET_HELP}>
          <select
            value={d.preset}
            onChange={(e) => setD((x) => ({ ...x, preset: e.target.value as PresetChoice }))}
            data-testid="preset-select"
          >
            <option value="">None (the defaults)</option>
            <option value="exercise">Exercise (machinery test)</option>
          </select>
        </Field>
        <MarketPresetField
          value={d.marketPreset ?? ''}
          onChange={(v) => setD((x) => ({ ...x, marketPreset: v }))}
          testId="market-preset-select"
        />
      </div>
      <NullMarketNote value={d.marketPreset ?? ''} />
      <fieldset className="m-0 flex min-w-0 flex-col gap-2 rounded-2 border border-border p-3">
        <legend className="px-1 text-meta font-semibold text-muted">Policy overrides</legend>
        <div className="flex flex-wrap items-center gap-2">
          <Button onClick={() => setShowAll((x) => !x)} pressed={showAll}>
            {showAll ? 'Show overridden only' : `Edit policy fields (${fields.length})`}
          </Button>
          <span className="text-meta text-muted">Fields left alone take the default.</span>
        </div>
        {shown.length > 0 && (
          <div className="grid gap-x-4 gap-y-2 sm:grid-cols-2 xl:grid-cols-4">
            {shown.map((f) => {
              const def = defaults.policy[f.key];
              const cur = d.policy[f.key];
              return f.kind === 'boolean' ? (
                <Field key={f.key} label={codeText(f.key)} hint={`Default ${valueText(def)}`}>
                  <select value={cur ?? String(def)} onChange={(e) => setPolicy(f.key, e.target.value)}>
                    <option value="true">yes</option>
                    <option value="false">no</option>
                  </select>
                </Field>
              ) : (
                <Field key={f.key} label={codeText(f.key)} hint={`Default ${valueText(def)}`} error={errors[f.key]}>
                  <input
                    inputMode="decimal"
                    value={cur ?? String(def)}
                    onChange={(e) => setPolicy(f.key, e.target.value)}
                  />
                </Field>
              );
            })}
          </div>
        )}
        <div aria-live="polite">
          {diff.length === 0 ? (
            <p className="m-0 text-meta text-muted" data-testid="overrides-diff">
              No overrides: the run uses the defaults of <code>GET /config/defaults</code>.
            </p>
          ) : (
            <table className="as-table w-auto" data-testid="overrides-diff">
              <caption className="sr-only">Overrides against the defaults</caption>
              <thead>
                <tr>
                  <th scope="col">Setting</th>
                  <th scope="col" className="text-right">
                    Default
                  </th>
                  <th scope="col" className="text-right">
                    This run
                  </th>
                  <th scope="col">
                    <span className="sr-only">Reset</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {diff.map((r) => (
                  <tr key={r.path}>
                    <th scope="row" className="mono font-normal text-text">
                      {r.path}
                    </th>
                    <td className="num max-w-none text-muted">
                      <span aria-hidden="true">− </span>
                      {r.from}
                    </td>
                    <td className="num max-w-none">
                      <span aria-hidden="true">+ </span>
                      {r.to}
                    </td>
                    <td className="max-w-none">
                      <Button
                        variant="ghost"
                        onClick={() =>
                          r.path === 'market.universe_size'
                            ? setD((x) => ({ ...x, universe: String(defaults.market.universe_size) }))
                            : r.path === 'burn_in_sessions'
                              ? setD((x) => ({ ...x, burnIn: String(defaults.burn_in_sessions) }))
                              : r.path === 'preset'
                                ? setD((x) => ({ ...x, preset: defaults.preset ?? '' }))
                                : setPolicy(r.path.slice(7) as PolicyKey, undefined)
                        }
                      >
                        Reset
                      </Button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </fieldset>
      {create.error && (
        <ErrorBox
          title={
            create.error instanceof ApiError && create.error.status === 409
              ? 'A paper run is already running.'
              : 'Could not create the run.'
          }
          error={create.error}
        />
      )}
      <div className="flex flex-wrap items-center gap-2">
        <Button type="submit" variant="primary" busy={create.isPending} busyLabel="Creating…">
          Create and open Desk
        </Button>
        <Button onClick={onCancel}>Cancel</Button>
        <span className="text-meta text-muted">Synthetic market · paper only · no live trading</span>
      </div>
    </form>
  );
}

export function NewRunForm({ onCancel }: { onCancel: () => void }) {
  const defaults = useDefaults();
  return (
    <Card title="New paper run">
      {defaults.error ? (
        <ErrorBox error={defaults.error} title="Could not load the defaults." onRetry={() => void defaults.refetch()} />
      ) : defaults.data ? (
        <Form defaults={defaults.data} onCancel={onCancel} />
      ) : (
        <Skeleton rows={4} />
      )}
    </Card>
  );
}
