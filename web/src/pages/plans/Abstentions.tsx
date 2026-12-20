/**
 * Abstentions (docs/12 §6.3 second tab): every recorded "a setup was forming but something stopped it", by code
 * with its meaning, so "why was nothing proposed" is answerable. Selecting one shows its evidence. An abstention
 * the engine kept as a shadow plan (`plan` set) links to that plan on the Plans tab (Shadow view).
 */
import { useMemo } from 'react';
import { Link, useSearchParams } from 'react-router';
import { codeText, int } from '../../lib/format.ts';
import { formatTime } from '../../lib/time.ts';
import type { Abstention, SymbolInfo } from '../../lib/types.ts';
import { EvidenceList } from '../../ui/evidence/EvidenceList.tsx';
import { FilterBar } from '../../ui/filters.tsx';
import { Facts, InspectorSection as Section } from '../../ui/inspector.tsx';
import { Badge, Empty } from '../../ui/kit.tsx';
import { type Column, DataTable, type DataTableProps, useUrlSelection } from '../../ui/table/DataTable.tsx';
import {
  ABSTAIN_MEANING,
  abstentionHeadline,
  abstentionKey,
  abstentionSummary,
  evidenceLine,
  hrefWithRun,
  parseAbstainCode,
} from './model.ts';

interface Row {
  a: Abstention;
  ticker: string;
  /** Link to the shadow plan made from this abstention, or null. */
  planHref: string | null;
}

const columns: Column<Row>[] = [
  {
    id: 'time',
    header: 'Time ET',
    sortValue: (r) => r.a.as_of,
    cell: (r) => <span className="tabular">{formatTime(r.a.as_of, { suffix: false })}</span>,
    className: 'w-16',
  },
  {
    id: 'ticker',
    header: 'Ticker',
    sortValue: (r) => r.ticker,
    filterText: (r) => r.ticker,
    cell: (r) => <span className="mono">{r.ticker}</span>,
    className: 'w-20',
  },
  {
    id: 'strategy',
    header: 'Strategy',
    sortValue: (r) => r.a.strategy.id,
    filterText: (r) => r.a.strategy.id,
    cell: (r) => <span className="mono text-meta">{r.a.strategy.id}</span>,
    className: 'w-44',
  },
  {
    id: 'code',
    header: 'Code',
    sortValue: (r) => r.a.code,
    filterText: (r) => r.a.code,
    cell: (r) => <Badge tone="warn">{codeText(r.a.code).toUpperCase()}</Badge>,
    className: 'w-40',
  },
  {
    id: 'meaning',
    header: 'Meaning',
    filterText: (r) => ABSTAIN_MEANING[r.a.code],
    cell: (r) => <span title={ABSTAIN_MEANING[r.a.code]}>{ABSTAIN_MEANING[r.a.code]}</span>,
  },
  {
    id: 'shadow',
    header: 'Shadow plan',
    sortValue: (r) => r.a.plan ?? undefined,
    filterText: (r) => (r.a.plan !== null ? `shadow plan ${r.a.plan}` : undefined),
    cell: (r) =>
      r.planHref ? (
        <Link to={r.planHref} onClick={(e) => e.stopPropagation()} data-testid="abstention-plan-link">
          plan {r.a.plan}
        </Link>
      ) : (
        <span className="text-faint" title="Not kept as a shadow plan">
          none
        </span>
      ),
    className: 'w-24',
  },
  {
    id: 'detail',
    header: 'Evidence',
    filterText: (r) => evidenceLine(r.a.detail),
    cell: (r) => (
      <span className="mono text-meta" title={evidenceLine(r.a.detail)}>
        {evidenceLine(r.a.detail)}
      </span>
    ),
  },
];

/** The Plans tab with the shadow plan selected, keeping the run and the day in view. */
function shadowPlanHref(plan: number, sp: URLSearchParams): string {
  const q: Record<string, string> = { shadow: 'all', plan: String(plan) };
  const day = sp.get('day');
  if (day) q.day = day;
  return hrefWithRun('/plans', q, `?${sp.toString()}`);
}

export function AbstentionsView({
  list,
  planCount,
  symbols,
  loading,
  fetching,
  error,
  onRetry,
  paging,
}: {
  paging?: DataTableProps<unknown>['paging'];
  list: readonly Abstention[] | undefined;
  planCount: number;
  symbols: Map<number, SymbolInfo>;
  loading: boolean;
  fetching: boolean;
  error: unknown;
  onRetry: () => void;
}) {
  const [sp] = useSearchParams();
  const code = parseAbstainCode(sp.get('code'));
  const [sel, setSel] = useUrlSelection('abst');
  const summary = useMemo(() => abstentionSummary(list ?? []), [list]);
  const rows = useMemo(
    () =>
      list
        ?.filter((a) => !code || a.code === code)
        .map(
          (a): Row => ({
            a,
            ticker: symbols.get(a.symbol)?.ticker ?? `#${a.symbol}`,
            planHref: a.plan !== null ? shadowPlanHref(a.plan, sp) : null,
          }),
        ),
    [list, code, symbols, sp],
  );
  const selected = rows?.find((r) => abstentionKey(r.a) === sel) ?? null;
  return (
    <div className="flex min-h-0 flex-1 flex-col xl:flex-row">
      <div className="flex min-w-0 flex-1 flex-col gap-3 px-4 py-3 xl:overflow-y-auto">
        {list && (
          <p className="m-0 text-body" data-testid="abstention-headline">
            {abstentionHeadline(planCount, list, paging?.total ?? null)}
          </p>
        )}
        {summary.length > 0 && (
          <FilterBar
            param="code"
            label="Filter abstentions by code"
            options={[
              { id: 'all', label: 'All codes', count: list?.length ?? 0 },
              ...summary.map((s) => ({ id: s.code, label: codeText(s.code), count: s.count })),
            ]}
          />
        )}
        <DataTable
          caption="Abstentions"
          param="a"
          rows={rows}
          columns={columns}
          rowKey={(r) => abstentionKey(r.a)}
          rowLabel={(r) => `${r.ticker} ${codeText(r.a.code)}`}
          selected={sel}
          onSelect={setSel}
          defaultSort="time:desc"
          filterable
          paging={paging}
          loading={loading}
          fetching={fetching}
          error={error ?? undefined}
          onRetry={onRetry}
          empty={
            <Empty title="No abstentions recorded today.">
              An abstention is recorded only when a playbook's setup was forming and something specific stopped it;
              setups that never form are skipped.
            </Empty>
          }
        />
      </div>
      <aside
        aria-label="Abstention detail"
        className="flex-none border-t border-border bg-surface xl:w-[var(--as-inspector-w)] xl:overflow-y-auto xl:border-t-0 xl:border-l"
      >
        <Section title="By code">
          {summary.length === 0 ? (
            <p className="m-0 text-muted">No codes yet.</p>
          ) : (
            <ul className="m-0 flex list-none flex-col gap-2 p-0">
              {summary.map((s) => (
                <li key={s.code} className="text-row">
                  <span className="font-semibold">{codeText(s.code)}</span>{' '}
                  <span className="tabular text-muted">× {int(s.count)}</span>
                  <span className="block text-meta text-muted">{ABSTAIN_MEANING[s.code]}</span>
                  <span className="block text-meta text-muted">
                    Strategies: <span className="mono">{s.strategies.join(', ')}</span>
                  </span>
                </li>
              ))}
            </ul>
          )}
        </Section>
        {selected && (
          <Section title="Selected abstention">
            <Facts
              items={[
                { label: 'Ticker', value: <span className="mono">{selected.ticker}</span> },
                {
                  label: 'Strategy',
                  value: <span className="mono">{`${selected.a.strategy.id} v${selected.a.strategy.version}`}</span>,
                },
                { label: 'At', value: formatTime(selected.a.as_of, { seconds: true }) },
                { label: 'Code', value: codeText(selected.a.code) },
                {
                  label: 'Shadow plan',
                  value: selected.planHref ? <Link to={selected.planHref}>plan {selected.a.plan}</Link> : 'none',
                },
              ]}
            />
            <p className="m-0 text-meta text-muted">{ABSTAIN_MEANING[selected.a.code]}</p>
            <EvidenceList items={selected.a.detail} label="Abstention evidence" ordered={false} />
          </Section>
        )}
      </aside>
    </div>
  );
}
