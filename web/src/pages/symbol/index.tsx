/**
 * Symbol (docs/12 §6.2): one symbol in depth. Full-width chart with timeframe switch and panes (volume in the chart;
 * RSI, probability history of the top hypothesis, realised-variance pace below), then tabs: Features, Plans, Trades,
 * Catalysts, Truth. Tab, timeframe, selection and the truth day live in the URL.
 */
import { useMemo } from 'react';
import { Link, useParams, useSearchParams } from 'react-router';
import { ApiError, useRunId } from '../../lib/api.ts';
import { change, multiple, num, pct, price } from '../../lib/format.ts';
import { CURRENT } from '../../lib/keys.ts';
import { useChannels, useLive } from '../../lib/live.ts';
import { formatTime, parseTs, tradingDayOf } from '../../lib/time.ts';
import type { FeatureSet, SymbolLive, Ts } from '../../lib/types.ts';
import { Badge, ErrorBox, PageHeader, Skeleton, Tabs, useTab } from '../../ui/kit.tsx';
import { RunGate } from '../../ui/shell/RunGate.tsx';
import { parseTf, planLevels, probHistory, rsiPoints, rvPacePoints, topIntradayKind } from './chart-model.ts';
import { FeaturesView } from './FeaturesTab.tsx';
import { CatalystsTab, PlansTab, TradesTab } from './ListTabs.tsx';
import { newestByAsOf, patternLabel, plansOf, SYMBOL_TABS, tradesOf } from './model.ts';
import { Pane } from './Pane.tsx';
import {
  useBars,
  useCatalysts,
  useFeatures,
  useIndicators,
  useInference,
  useInferenceHistory,
  useSymbolDetail,
  useSymbolPlans,
  useSymbolTrades,
} from './queries.ts';
import { SymbolChart } from './SymbolChart.tsx';
import { TruthTab } from './TruthTab.tsx';

const TFS = ['1m', '5m', '15m', '1d'] as const;
const selectFeatures = (v: SymbolLive | undefined) => v?.features ?? null;

function SymbolScreen() {
  const { ticker: raw = '' } = useParams();
  const ticker = raw.toUpperCase();
  const run = useRunId();
  const readOnly = run !== CURRENT;
  const [sp] = useSearchParams();
  const tf = parseTf(sp.get('tf'), '1m');
  useChannels(readOnly ? [] : [`symbol:${ticker}`, 'plans', 'orders', 'trades']);
  const liveFeatures = useLive<SymbolLive, FeatureSet | null>(`symbol:${ticker}`, selectFeatures);

  const detail = useSymbolDetail(ticker);
  const features = useFeatures(ticker);
  const inference = useInference(ticker);
  const plans = useSymbolPlans(ticker);
  const trades = useSymbolTrades(ticker);
  const catalysts = useCatalysts(ticker);
  const bars = useBars(ticker, tf);
  const bars1m = useBars(ticker, '1m');
  const ind = useIndicators(ticker, tf);
  const history = useInferenceHistory(ticker);
  const tab = useTab(SYMBOL_TABS);

  const symbolId = detail.data?.info.id;
  const fs = readOnly ? features.data : newestByAsOf(features.data, liveFeatures);
  const myPlans = useMemo(() => plansOf(plans.data, symbolId), [plans.data, symbolId]);
  const myTrades = useMemo(() => tradesOf(trades.data, symbolId), [trades.data, symbolId]);
  const planSel = sp.get('plan');
  const selectedPlan = myPlans.find((p) => String(p.id) === planSel) ?? null;
  const levels = useMemo(() => planLevels(selectedPlan), [selectedPlan]);

  const lastBar = bars1m.data?.[bars1m.data.length - 1];
  const today = lastBar ? tradingDayOf(parseTs(lastBar.ts) ?? 0) : null;
  const chartBars = bars.data ?? [];
  const span: [Ts, Ts] | null =
    tf !== '1d' && chartBars.length > 1 ? [chartBars[0]!.ts, chartBars[chartBars.length - 1]!.ts] : null;
  // The panes follow the chart's evenly spaced bars, so their lines sit under the candles they belong to.
  const axis = span ? chartBars.map((b) => b.ts) : undefined;
  const top = topIntradayKind(history.data ?? []);
  const topStatus = history.data?.[history.data.length - 1]?.intraday.find((h) => h.kind === top)?.prob;
  const pace = useMemo(() => rvPacePoints(ind.data), [ind.data]);
  const paceKnown = pace.some((p) => p.value !== null);
  const todayBars = today ? (bars1m.data ?? []).filter((b) => tradingDayOf(parseTs(b.ts) ?? 0) === today) : [];
  const todaySpan: [Ts, Ts] | null =
    todayBars.length > 1 ? [todayBars[0]!.ts, todayBars[todayBars.length - 1]!.ts] : null;

  const d = detail.data;
  const notFound = detail.error instanceof ApiError && detail.error.status === 404;
  const runQ = sp.get('run');

  return (
    <div className="flex flex-col gap-3 pb-6">
      <PageHeader
        title={`Symbol ${ticker}`}
        subtitle={
          d ? (
            <span className="flex flex-wrap items-center gap-x-3 gap-y-1">
              <span className="text-text">{d.info.name}</span>
              <span>
                {d.info.sector.replace(/_/g, ' ')} · {d.info.archetype.replace(/_/g, ' ')}
              </span>
              <span className="tabular text-text">{price(d.last, d.info.tick)}</span>
              <span
                className={`tabular ${d.change_pct === null ? '' : d.change_pct > 0 ? 'text-up' : d.change_pct < 0 ? 'text-down' : ''}`}
              >
                {change(d.change_pct)}
              </span>
              {d.tags.map((t) => (
                <Badge key={t} tone={t === 'pump_risk' ? 'warn' : 'neutral'}>
                  {t === 'pump_risk' ? 'pump-pattern risk' : t.replace(/_/g, ' ')}
                </Badge>
              ))}
              {d.quality?.stale && <Badge tone="warn">◷ STALE</Badge>}
              {d.quality?.halted && <Badge tone="danger">⏹ HALTED</Badge>}
            </span>
          ) : detail.isLoading ? (
            'Loading…'
          ) : undefined
        }
        actions={
          <Link
            className="as-btn"
            data-variant="secondary"
            to={`/?${runQ ? `run=${runQ}&` : ''}sel=${encodeURIComponent(ticker)}`}
          >
            Open on Desk
          </Link>
        }
      />
      <div className="flex flex-col gap-3 px-4">
        {detail.error ? (
          <ErrorBox
            error={detail.error}
            title={notFound ? `There is no symbol ${ticker} in this run.` : 'Could not load the symbol.'}
            onRetry={notFound ? undefined : () => void detail.refetch()}
          />
        ) : null}
        <section aria-label="Chart and panes" className="rounded-2 border border-border bg-surface p-3">
          <SymbolChart ticker={ticker} timeframes={TFS} height={320} levels={levels} showEvents />
          <div className="mt-2 flex flex-col">
            <p className="m-0 py-1 text-meta text-muted">
              Volume is drawn along the bottom of the price chart.
              {selectedPlan ? ` Levels of plan #${selectedPlan.id} are drawn (selected in the Plans tab).` : ''}
            </p>
            <Pane
              title="RSI (14)"
              points={rsiPoints(ind.data)}
              domain={[0, 100]}
              refs={[30, 70]}
              span={span}
              axis={axis}
              fmt={(x) => num(x, 1)}
              empty={ind.error ? 'Indicators failed to load' : 'Not in the indicator response'}
            />
            <Pane
              title={`P(${top ? patternLabel(top) : 'top hypothesis'})`}
              points={probHistory(history.data ?? [], top)}
              domain={[0, 1]}
              refs={[0.5]}
              span={span ?? todaySpan}
              axis={axis}
              fmt={(x) => num(x, 2)}
              note={topStatus ? `${topStatus.status} n=${topStatus.n} · top day type now` : undefined}
              empty={history.error ? 'History failed to load' : 'No inference history yet'}
            />
            <Pane
              title="Realised-variance pace"
              points={paceKnown ? pace : []}
              refs={[1]}
              span={span ?? todaySpan}
              axis={axis}
              fmt={(x) => multiple(x, 2)}
              note={paceKnown ? `Engine series · now ${multiple(fs?.intraday.rv_pace, 2)}` : undefined}
              empty={
                tf === '1d'
                  ? 'Not defined for daily bars'
                  : readOnly
                    ? 'The engine keeps no pace series for stored runs'
                    : ind.error
                      ? 'Indicators failed to load'
                      : 'No pace yet (needs regular-session minutes)'
              }
            />
          </div>
        </section>
        <section aria-label="Details" className="flex flex-col gap-3">
          <Tabs
            label={`${ticker} details`}
            tabs={SYMBOL_TABS.map((t) => ({
              ...t,
              count: t.id === 'plans' ? myPlans.length : t.id === 'trades' ? myTrades.length : undefined,
            }))}
          />
          <div role="tabpanel" aria-label={SYMBOL_TABS.find((t) => t.id === tab)?.label}>
            {tab === 'features' && (
              <FeaturesView
                data={fs}
                error={features.error}
                loading={features.isLoading}
                onRetry={() => void features.refetch()}
              />
            )}
            {tab === 'plans' && (
              <PlansTab
                ticker={ticker}
                plans={plans.data && detail.data ? myPlans : undefined}
                loading={plans.isLoading || detail.isLoading}
                error={plans.error}
                onRetry={() => void plans.refetch()}
              />
            )}
            {tab === 'trades' && (
              <TradesTab
                ticker={ticker}
                trades={trades.data && detail.data ? myTrades : undefined}
                loading={trades.isLoading || detail.isLoading}
                error={trades.error}
                onRetry={() => void trades.refetch()}
              />
            )}
            {tab === 'catalysts' && (
              <CatalystsTab
                ticker={ticker}
                items={catalysts.data}
                loading={catalysts.isLoading}
                error={catalysts.error}
                onRetry={() => void catalysts.refetch()}
              />
            )}
            {tab === 'truth' && <TruthTab ticker={ticker} today={today} readOnly={readOnly} />}
          </div>
          {fs && (
            <p className="m-0 text-meta text-muted">
              Features as of {formatTime(fs.as_of)} · ATR {pct(fs.daily.atr_pct)} · inference model v
              {inference.data?.model_version ?? '—'}
            </p>
          )}
        </section>
      </div>
      {!d && detail.isLoading && (
        <div className="px-4">
          <Skeleton rows={2} />
        </div>
      )}
    </div>
  );
}

export default function SymbolPage() {
  const { ticker = '' } = useParams();
  return (
    <RunGate title={`Symbol ${ticker}`} why="A symbol page reads the active paper run, or a stored run chosen in Lab.">
      <SymbolScreen />
    </RunGate>
  );
}
