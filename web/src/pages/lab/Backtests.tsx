/**
 * Backtests (docs/12 §6.7, docs/11 §8, WP-46 §6): start a multi-seed backtest (market preset, burn-in from the
 * server default, `--set`-style overrides and a sweep grid), watch its progress (polled), open a report
 * (`?report=`) or a sweep (`?sweep=`), and compare two reports by seed (`?pair=`). Held-out seeds (1001–1100) are allowed but warned about.
 */

import { type FormEvent, useState } from 'react';
import { useSearchParams } from 'react-router';
import { backtestProgress, listOrder } from '../../lib/adapt/backtests.ts';
import { int, moneySigned, rMultiple } from '../../lib/format.ts';
import { pagingOf } from '../../lib/paged.ts';
import type { BacktestCreated, BacktestListItem } from '../../lib/types.ts';
import { Badge, Button, Card, Empty, ErrorBox, Field, StateBadge } from '../../ui/kit.tsx';
import { type Column, DataTable, useUrlSelection } from '../../ui/table/DataTable.tsx';
import { MarketPresetField, NullMarketNote } from './MarketPresetField.tsx';
import { MethodsFields } from './methods/MethodsFields.tsx';
import { type OverrideRow, type SweepRow, validateMethods } from './methods/model.ts';
import { PairPicker } from './methods/PairView.tsx';
import { useConfigKeys } from './methods/queries.ts';
import { type BacktestDraft, PRESET_HELP, type PresetChoice, validateBacktest } from './model.ts';
import { useBacktests, useDefaults, useStartBacktest } from './queries.ts';

/** A progress bar with its words (the words carry the meaning). */
export function ProgressBar({ fraction, text }: { fraction: number; text: string }) {
  const w = 96;
  return (
    <span className="inline-flex items-center gap-2">
      <svg width={w} height={8} viewBox={`0 0 ${w} 8`} aria-hidden="true" className="flex-none">
        <rect x={0} y={0} width={w} height={8} rx={2} className="fill-inset stroke-control" strokeWidth={1} />
        <rect x={0} y={0} width={Math.round(fraction * w)} height={8} rx={2} className="fill-accent" />
      </svg>
      <span className="text-meta tabular">{text}</span>
    </span>
  );
}

function StartForm({ onStarted }: { onStarted: (r: BacktestCreated) => void }) {
  const defaults = useDefaults();
  const keys = useConfigKeys();
  const defaultBurnIn = defaults.data?.burn_in_sessions ?? null;
  const [d, setD] = useState<BacktestDraft>({
    from: '1',
    count: '20',
    sessions: '20',
    universe: '',
    label: '',
    preset: '',
    marketPreset: '',
    burnIn: '',
  });
  const [overrides, setOverrides] = useState<OverrideRow[]>([]);
  const [sweeps, setSweeps] = useState<SweepRow[]>([]);
  const [submitted, setSubmitted] = useState(false);
  const start = useStartBacktest();
  const v = validateBacktest(d, defaultBurnIn);
  const m = validateMethods(overrides, sweeps, keys.data ?? []);
  const errors = submitted ? v.errors : {};
  const set =
    (k: 'from' | 'count' | 'sessions' | 'universe' | 'label' | 'burnIn') => (e: { target: { value: string } }) =>
      setD((x) => ({ ...x, [k]: e.target.value }));
  const submit = (e: FormEvent) => {
    e.preventDefault();
    setSubmitted(true);
    if (!v.body || !m.ok) return;
    const body = { ...v.body };
    if (Object.keys(m.set).length) body.set = m.set as never;
    if (Object.keys(m.sweep).length) body.sweep = m.sweep as never;
    start.mutate(body, { onSuccess: onStarted });
  };
  return (
    <form onSubmit={submit} noValidate aria-label="Start a backtest" className="flex min-w-0 flex-col gap-3">
      <div className="flex flex-wrap items-end gap-3">
        <Field label="First seed" error={errors.from}>
          <input inputMode="numeric" value={d.from} onChange={set('from')} className="w-28" />
        </Field>
        <Field label="Seeds" error={errors.count} hint="1–100">
          <input inputMode="numeric" value={d.count} onChange={set('count')} className="w-24" />
        </Field>
        <Field label="Sessions per seed" error={errors.sessions}>
          <input inputMode="numeric" value={d.sessions} onChange={set('sessions')} className="w-28" />
        </Field>
        <Field label="Universe size" error={errors.universe} hint="Blank: the server default">
          <input inputMode="numeric" value={d.universe} onChange={set('universe')} className="w-28" />
        </Field>
        <Field
          label="Burn-in sessions"
          error={errors.burnIn}
          hint={defaultBurnIn === null ? 'Blank: the server default' : `Blank: the default, ${defaultBurnIn}`}
        >
          <input
            inputMode="numeric"
            value={d.burnIn}
            onChange={set('burnIn')}
            placeholder={defaultBurnIn === null ? '' : String(defaultBurnIn)}
            className="w-28"
            data-testid="backtest-burn-in"
          />
        </Field>
        <Field label="Label" hint="Optional; trials are counted per label family">
          <input value={d.label} onChange={set('label')} className="w-64" />
        </Field>
        <Field label="Preset" hint="Exercise tests the machinery only">
          <select
            value={d.preset}
            onChange={(e) => setD((x) => ({ ...x, preset: e.target.value as PresetChoice }))}
            title={PRESET_HELP}
            data-testid="backtest-preset"
          >
            <option value="">None (the defaults)</option>
            <option value="exercise">Exercise</option>
          </select>
        </Field>
        <MarketPresetField
          value={d.marketPreset ?? ''}
          onChange={(mp) => setD((x) => ({ ...x, marketPreset: mp }))}
          testId="backtest-market-preset"
        />
      </div>
      <NullMarketNote value={d.marketPreset ?? ''} />
      {keys.error ? (
        <ErrorBox
          title="Could not load the configuration keys."
          error={keys.error}
          onRetry={() => void keys.refetch()}
        />
      ) : (
        <MethodsFields
          keys={keys.data ?? []}
          overrides={overrides}
          sweeps={sweeps}
          errors={submitted ? m.errors : null}
          points={m.points}
          onOverrides={setOverrides}
          onSweeps={setSweeps}
        />
      )}
      <div className="flex flex-wrap items-center gap-3">
        <Button type="submit" variant="primary" busy={start.isPending} busyLabel="Starting…">
          {m.points > 1 ? `Start sweep (${m.points} reports)` : 'Start backtest'}
        </Button>
        {v.warning && (
          <p className="m-0 flex items-center gap-2 text-meta" role="note">
            <Badge tone="warn">
              <span aria-hidden="true">⚠</span> held-out seeds
            </Badge>
            {v.warning}
          </p>
        )}
      </div>
      {start.error && <ErrorBox title="Could not start the backtest." error={start.error} />}
    </form>
  );
}

export function BacktestsTab() {
  const [sp, setSp] = useSearchParams();
  const list = useBacktests();
  const items = list.data ?? [];
  const order = listOrder(items);
  const [sel, setSel] = useUrlSelection('bt');
  const open = (id: string) => {
    const next = new URLSearchParams(sp);
    next.set('report', id);
    setSp(next);
  };
  const columns: Column<BacktestListItem>[] = [
    {
      id: 'id',
      header: 'Report',
      sortValue: (b) => b.report_id,
      filterText: (b) => `${b.report_id} ${b.label ?? ''}`,
      cell: (b) => <span className="mono">{b.report_id}</span>,
      className: 'w-44',
    },
    {
      id: 'label',
      header: 'Label',
      sortValue: (b) => b.label ?? '',
      cell: (b) => b.label ?? <span className="text-muted">—</span>,
    },
    {
      id: 'status',
      header: 'Status',
      sortValue: (b) => b.status,
      cell: (b) => <StateBadge state={b.status} />,
      className: 'w-32',
    },
    {
      id: 'progress',
      header: 'Progress',
      cell: (b) => {
        const p = backtestProgress(b);
        return <ProgressBar fraction={p.fraction} text={p.text} />;
      },
      className: 'w-60',
    },
    {
      id: 'net',
      header: 'Median net',
      numeric: true,
      sortValue: (b) => b.net_median,
      cell: (b) =>
        b.net_median === null ? (
          <span className="text-muted">—</span>
        ) : (
          <span className="tabular">{moneySigned(b.net_median)}</span>
        ),
      className: 'w-28',
    },
    {
      id: 'exp',
      header: 'Median expectancy',
      numeric: true,
      sortValue: (b) => b.expectancy_r,
      cell: (b) =>
        b.expectancy_r === null ? (
          <span className="text-muted">—</span>
        ) : (
          <span className="tabular">{rMultiple(b.expectancy_r)}</span>
        ),
      className: 'w-36',
    },
    {
      // The list has no creation time; the engine's order is newest first (queued and running ones first).
      id: 'order',
      header: 'Order',
      numeric: true,
      sortValue: (b) => -(order.get(b.report_id) ?? 0),
      cell: (b) => <span className="tabular text-muted">{int((order.get(b.report_id) ?? 0) + 1)}</span>,
      className: 'w-20',
    },
  ];
  return (
    <div className="flex min-w-0 flex-col gap-3">
      <Card title="Start a backtest">
        <StartForm
          onStarted={(r) => {
            setSel(r.report_id);
            if (r.sweep_id) {
              const next = new URLSearchParams(window.location.search);
              next.set('sweep', r.sweep_id);
              setSp(next);
            }
          }}
        />
      </Card>
      <Card title="Compare two reports by seed">
        <PairPicker items={items} />
      </Card>
      <div className="flex flex-wrap items-center gap-2">
        <Button disabled={!sel} onClick={() => sel && open(sel)}>
          Open report{sel ? ` ${sel}` : ''}
        </Button>
        <span className="text-meta text-muted">j/k select · Enter opens · running backtests refresh every second</span>
      </div>
      <DataTable
        caption="Backtests"
        paging={pagingOf(list)}
        rows={items}
        columns={columns}
        rowKey={(b) => b.report_id}
        rowLabel={(b) => b.report_id}
        selected={sel}
        onSelect={setSel}
        onOpen={open}
        param="b-"
        defaultSort="order:desc"
        filterable
        loading={list.isLoading}
        error={list.error}
        onRetry={() => void list.refetch()}
        empty={
          <Empty title="No backtests yet.">Start one above: several seeds give an honest spread of results.</Empty>
        }
      />
      <p className="m-0 text-meta text-muted">
        {int(list.total ?? items.length)} reports · every result is on the synthetic market
      </p>
    </div>
  );
}
