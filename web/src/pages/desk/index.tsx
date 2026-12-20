/**
 * Desk (docs/12 §6.1), the home screen: screener (left, 44%), chart (centre) and inspector (right). Selecting a row
 * loads the chart and the inspector; Enter opens the symbol page. Selection, list tab, filters, timeframe, selected
 * plan and evidence live in the URL; the plan under the pointer is transient.
 */
import { useMemo, useState } from 'react';
import { Link, useNavigate, useSearchParams } from 'react-router';
import { useRunId } from '../../lib/api.ts';
import { change, codeText, price } from '../../lib/format.ts';
import { CURRENT } from '../../lib/keys.ts';
import { quoteKey, useLive } from '../../lib/live.ts';
import { usePositions } from '../../lib/queries.ts';
import type { QuoteRow } from '../../lib/types.ts';
import { InspectorPane, InspectorToggle, useInspectorDrawer } from '../../ui/inspector.tsx';
import { Badge, PageHeader } from '../../ui/kit.tsx';
import { RunGate } from '../../ui/shell/RunGate.tsx';
import { useUrlSelection } from '../../ui/table/DataTable.tsx';
import { planLevels } from '../symbol/chart-model.ts';
import { plansOf } from '../symbol/model.ts';
import { useSymbolDetail, useSymbolPlans } from '../symbol/queries.ts';
import { SymbolChart } from '../symbol/SymbolChart.tsx';
import { Inspector } from './Inspector.tsx';
import { effectiveSelection, levelsPlan, tagText } from './model.ts';
import { OrderForm } from './OrderForm.tsx';
import { useRegime, useScreener, useSymbolState } from './queries.ts';
import { Screener } from './Screener.tsx';

const DESK_TFS = ['1m', '5m', '15m'] as const;
const DESK_START: [number, number] = [9, 0];

function LiveLast({ ticker, fallback }: { ticker: string; fallback: number | null }) {
  const last = useLive<QuoteRow, number | undefined>(quoteKey(ticker), (q) => q?.[1]);
  const chg = useLive<QuoteRow, number | null | undefined>(quoteKey(ticker), (q) => q?.[2]);
  const c = chg === undefined ? null : chg;
  return (
    <span className="flex items-baseline gap-2 tabular">
      <span className="text-section font-semibold">{price(last ?? fallback)}</span>
      <span className={c === null ? 'text-muted' : c > 0 ? 'text-up' : c < 0 ? 'text-down' : ''}>{change(c)}</span>
    </span>
  );
}

function DeskScreen() {
  const run = useRunId();
  const readOnly = run !== CURRENT;
  const navigate = useNavigate();
  const [sp] = useSearchParams();
  const [sel, setSel] = useUrlSelection('sel');
  const [hovered, setHovered] = useState<number | null>(null);
  const drawer = useInspectorDrawer();
  const { snapshot, query } = useScreener();
  const { regime } = useRegime();
  const rows = snapshot?.candidates;
  const ticker = effectiveSelection(rows ?? [], sel);
  const row = rows?.find((r) => r.ticker === ticker);
  const detail = useSymbolDetail(ticker ?? '');
  const symbolId = row?.symbol ?? detail.data?.info.id;
  const state = useSymbolState(ticker);
  const plansQ = useSymbolPlans(ticker ?? '');
  const positions = usePositions();
  const plans = useMemo(() => plansOf(plansQ.data, symbolId), [plansQ.data, symbolId]);
  const drawn = levelsPlan(plans, hovered, sp.get('plan'));
  const levels = useMemo(() => planLevels(drawn), [drawn]);
  const position = positions.data?.find((p) => p.symbol === symbolId);
  const runQ = sp.get('run');
  const symbolHref = (t: string) => `/symbol/${encodeURIComponent(t)}${runQ ? `?run=${runQ}` : ''}`;

  const select = (t: string | null) => {
    setHovered(null);
    setSel(t);
  };

  return (
    <div className="flex min-h-full flex-col xl:h-full">
      <PageHeader
        title="Desk"
        subtitle={`Screener, chart and inspector${readOnly ? ' · stored run, read-only' : ' · active paper run'}. Select with j/k, open with Enter, filter with /. Synthetic market.`}
      />
      <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,58%)_minmax(0,1fr)] border-t border-border xl:grid-cols-[minmax(0,44%)_minmax(0,1fr)_22.5rem] min-[112.5rem]:grid-cols-[minmax(0,44%)_minmax(0,1fr)_26rem]">
        <div className="flex min-h-0 min-w-0 flex-col p-3">
          <Screener
            snapshot={snapshot}
            loading={query.isLoading}
            fetching={query.isFetching}
            error={query.error}
            onRetry={() => void query.refetch()}
            selected={ticker}
            onSelect={select}
            onOpen={(t) => navigate(symbolHref(t))}
          />
        </div>
        <section
          aria-label={ticker ? `Chart of ${ticker}` : 'Chart'}
          className="flex min-h-0 min-w-0 flex-col gap-2 overflow-y-auto border-l border-border p-3"
        >
          {ticker ? (
            <>
              <div className="flex flex-wrap items-baseline justify-between gap-2">
                <div className="flex min-w-0 flex-wrap items-baseline gap-x-3">
                  <h2 className="m-0 mono text-section font-semibold">{ticker}</h2>
                  <LiveLast ticker={ticker} fallback={row?.last ?? detail.data?.last ?? null} />
                  {detail.data && <span className="truncate text-meta text-muted">{detail.data.info.name}</span>}
                </div>
                <span className="flex items-center gap-2">
                  <InspectorToggle drawer={drawer}>Show inspector</InspectorToggle>
                  <Link to={symbolHref(ticker)} className="text-meta text-accent underline">
                    Open {ticker} in depth
                  </Link>
                </span>
              </div>
              {row && (row.tags.length > 0 || row.rejections.length > 0) && (
                <div className="flex flex-wrap gap-1">
                  {row.rejections.map((c) => (
                    <Badge key={c} tone="danger">
                      ✕ {codeText(c)}
                    </Badge>
                  ))}
                  {row.tags.map((t) => (
                    <Badge key={t} tone={t === 'pump_risk' ? 'warn' : 'neutral'}>
                      {tagText(t)}
                    </Badge>
                  ))}
                </div>
              )}
              <SymbolChart
                ticker={ticker}
                timeframes={DESK_TFS}
                height={420}
                levels={levels}
                version={snapshot?.as_of ?? undefined}
                startAt={DESK_START}
                showEvents
              />
              {drawn && (
                <p className="m-0 text-meta text-muted" data-testid="levels-source">
                  Levels of plan #{drawn.id} ({drawn.strategy.id}, {drawn.status}){' '}
                  {hovered === drawn.id ? 'while pointed at' : 'selected in the inspector'}.
                </p>
              )}
            </>
          ) : (
            <p className="m-0 text-muted">{query.isLoading ? 'Loading…' : 'Select a symbol in the screener.'}</p>
          )}
        </section>
        <InspectorPane label={ticker ? `Inspector for ${ticker}` : 'Inspector'} drawer={drawer} fill>
          <Inspector
            ticker={ticker}
            row={row}
            regime={regime}
            features={state.features}
            inference={state.inference}
            inferenceError={state.inferenceQuery.error}
            inferenceLoading={state.inferenceQuery.isLoading}
            plans={plansQ.data && symbolId !== undefined ? plans : undefined}
            plansError={plansQ.error}
            position={position}
            onHoverPlan={setHovered}
            footer={
              ticker ? (
                <OrderForm
                  key={ticker}
                  ticker={ticker}
                  symbolId={symbolId}
                  last={row?.last ?? detail.data?.last ?? null}
                  readOnly={readOnly}
                />
              ) : null
            }
          />
        </InspectorPane>
      </div>
    </div>
  );
}

export default function DeskPage() {
  return (
    <RunGate title="Desk" why="The Desk shows the active paper run's screener, chart and inspector.">
      <DeskScreen />
    </RunGate>
  );
}
