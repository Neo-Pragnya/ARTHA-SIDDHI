/**
 * `/dev/kit` — every kit component, the table, the charts and the evidence components with fixture data, in
 * typical, empty, loading, error and long-label states. The data comes from the fixture session run in the page.
 */
import { type ReactNode, useMemo, useRef, useState } from 'react';
import { reliabilityBins } from '../../../fixtures/reports.ts';
import { FixtureSession } from '../../../fixtures/session.ts';
import { ApiError } from '../../lib/api.ts';
import { change, compact, money, pct, price, rMultiple } from '../../lib/format.ts';
import type { PlanTrailResponse, Prob, ScreenerRow } from '../../lib/types.ts';
import { BUCKET_META } from '../../ui/buckets.ts';
import { EquityChart } from '../../ui/charts/EquityChart.tsx';
import { histogram } from '../../ui/charts/geometry.ts';
import { PriceChart, type PriceChartHandle } from '../../ui/charts/PriceChart.tsx';
import { BucketBar, Histogram, ProbBar, Reliability, Sparkline } from '../../ui/charts/svg.tsx';
import { CheckList } from '../../ui/evidence/CheckList.tsx';
import { EvidenceList } from '../../ui/evidence/EvidenceList.tsx';
import { PlanTrail } from '../../ui/evidence/PlanTrail.tsx';
import { ProbCell } from '../../ui/evidence/ProbCell.tsx';
import { ICON_NAMES, Icon } from '../../ui/icons.tsx';
import {
  Badge,
  Button,
  Card,
  Dialog,
  Empty,
  ErrorBox,
  Field,
  focusFirstInvalid,
  Keys,
  Loading,
  Missing,
  PageHeader,
  Skeleton,
  Stale,
  StateBadge,
  Tabs,
  Tooltip,
  useTab,
} from '../../ui/kit.tsx';
import { STATE_STYLE } from '../../ui/kit-model.ts';
import { type Column, DataTable, useUrlSelection } from '../../ui/table/DataTable.tsx';

function useFixture() {
  return useMemo(() => {
    const s = new FixtureSession(7);
    s.advance(150);
    return s;
  }, []);
}

const columns: Column<ScreenerRow>[] = [
  {
    id: 'rank',
    header: '#',
    numeric: true,
    sortValue: (r) => r.rank,
    cell: (r) => r.rank ?? <Missing why="Not eligible" />,
  },
  {
    id: 'ticker',
    header: 'Ticker',
    sortValue: (r) => r.ticker,
    filterText: (r) => r.ticker,
    cell: (r) => <span className="mono">{r.ticker}</span>,
  },
  {
    id: 'score',
    header: 'Score',
    numeric: true,
    firstDir: 'desc',
    sortValue: (r) => r.score,
    text: (r) => r.score.toFixed(1),
    cell: (r) => r.score.toFixed(1),
  },
  {
    id: 'last',
    header: 'Last',
    numeric: true,
    sortValue: (r) => r.last,
    text: (r) => price(r.last),
    cell: (r) => price(r.last),
  },
  {
    id: 'chg',
    header: 'Change',
    numeric: true,
    firstDir: 'desc',
    sortValue: (r) => r.change_pct,
    text: (r) => change(r.change_pct),
    cell: (r) => (
      <span className={r.change_pct === null ? '' : r.change_pct > 0 ? 'text-up' : r.change_pct < 0 ? 'text-down' : ''}>
        {change(r.change_pct)}
      </span>
    ),
  },
  {
    id: 'rvol',
    header: 'RVOL',
    numeric: true,
    firstDir: 'desc',
    sortValue: (r) => r.rvol,
    cell: (r) => (r.rvol === null ? <Missing why="Warming up" /> : `${r.rvol.toFixed(1)}×`),
  },
  {
    id: 'dv',
    header: '$ vol',
    numeric: true,
    firstDir: 'desc',
    sortValue: (r) => r.dollar_volume,
    cell: (r) => compact(r.dollar_volume),
  },
  {
    id: 'tags',
    header: 'Tags',
    filterText: (r) => r.tags.join(' '),
    cell: (r) =>
      r.tags.length ? r.tags.map((t) => t.replace(/_/g, ' ')).join(', ') : <span className="text-faint">none</span>,
  },
  { id: 'spark', header: 'Trend', cell: (r) => <Sparkline values={r.spark} label={`${r.ticker} trend`} /> },
];

function Section({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <section id={id} aria-labelledby={`${id}-h`} className="flex flex-col gap-3">
      <h2 id={`${id}-h`} className="m-0 text-section font-semibold">
        {title}
      </h2>
      {children}
    </section>
  );
}

const TABS = [
  { id: 'typical', label: 'Typical' },
  { id: 'empty', label: 'Empty', count: 0 },
  { id: 'loading', label: 'Loading' },
  { id: 'error', label: 'Error' },
  { id: 'long', label: 'Long labels' },
];

export default function KitGallery() {
  const s = useFixture();
  const [dialog, setDialog] = useState(false);
  const [busy, setBusy] = useState(false);
  const [pressed, setPressed] = useState(true);
  const [sel, setSel] = useUrlSelection('sel');
  const formRef = useRef<HTMLFormElement>(null);
  const chartRef = useRef<PriceChartHandle>(null);
  const state = useTab(TABS, 'state');
  const apiError = new ApiError(503, {
    error: {
      code: 'internal',
      message: 'The engine did not answer in time.',
      request_id: 'a1b2c3d4e5f60718',
      details: null,
    },
  });

  const rows = s.lastScan?.candidates ?? [];
  const longRows: ScreenerRow[] = rows.slice(0, 6).map((r) => ({
    ...r,
    ticker: `${r.ticker}-WITH-A-VERY-LONG-IDENTIFIER-THAT-MUST-TRUNCATE`,
    tags: ['gap_up', 'high_rvol', 'squeeze', 'trend_day', 'near_high', 'catalyst', 'illiquid', 'pump_risk'],
  }));
  const sym = rows.find((r) => r.eligible) ?? rows[0];
  const symId = sym?.symbol ?? 1;
  const bars = s.market.bars(symId, '1m', 400);
  const f = s.market.features(symId);
  const inf = s.market.inference(symId);
  const a = s.account;
  const plan = [...a.plans].reverse().find((p) => p.status === 'closed') ?? a.plans[0];
  const trail: PlanTrailResponse | null = plan
    ? {
        plan,
        allocation: a.allocations.get(plan.id) ?? null,
        decision: a.decisions.find((d) => d.subject.type === 'plan' && d.subject.plan === plan.id) ?? null,
        orders: a.orders.filter((o) => o.intent.plan === plan.id),
        fills: a.fills.filter((x) => a.orders.some((o) => o.id === x.order && o.intent.plan === plan.id)),
        trade: a.trades.find((t) => t.plan === plan.id) ?? null,
        resolution: null,
      }
    : null;
  const rejected = a.decisions.find((d) => !d.approved) ?? a.decisions[0];
  const snap = a.snapshot();
  const probs: (Prob | null)[] = [
    { p: 0.58, raw: 0.6, lo: 0.51, hi: 0.65, status: 'calibrated', n: 212 },
    { p: 0.42, raw: 0.45, lo: 0.3, hi: 0.55, status: 'shrunk', n: 48 },
    { p: 0.31, raw: 0.31, lo: 0.1, hi: 0.5, status: 'uncalibrated', n: 6 },
    { p: 0.91, raw: 0.9, lo: 0.86, hi: 0.95, status: 'calibrated', n: 400 },
    null,
  ];
  const rValues = a.trades.length > 4 ? a.trades.map((t) => t.r) : [-1, -1, -0.4, 0.2, 0.5, 1.1, 2, 2, -0.8, 0.1];
  const vwap = useMemo(() => {
    let pv = 0;
    let v = 0;
    return bars.map((b) => {
      if (b.session === 'regular') {
        pv += b.vwap * b.v;
        v += b.v;
      }
      return { ts: b.ts, value: v > 0 ? pv / v : null };
    });
  }, [bars]);
  const equity = Array.from({ length: 80 }, (_, i) => ({
    ts: new Date(Date.parse('2025-01-14T14:30:00Z') + i * 5 * 60_000).toISOString(),
    equity: 100_000 + 40 * i + 400 * Math.sin(i / 6),
    cash: 60_000,
    gross_exposure: 40_000,
    drawdown: Math.max(0, -Math.sin(i / 6) * 0.004),
  }));
  const lastBar = bars[bars.length - 1];

  return (
    <div className="pb-8">
      <PageHeader
        title="Kit gallery"
        subtitle="Development view: every component with fixture data in typical, empty, loading, error and long-label states."
      />
      <div className="flex flex-col gap-8 px-4">
        <Section id="buttons" title="Buttons">
          <div className="flex flex-wrap items-center gap-2">
            <Button variant="primary">Primary</Button>
            <Button>Secondary</Button>
            <Button variant="ghost">Ghost</Button>
            <Button variant="danger" icon="kill">
              Danger
            </Button>
            <Button disabled>Disabled</Button>
            <Button
              variant="primary"
              busy={busy}
              busyLabel="Saving…"
              onClick={() => {
                setBusy(true);
                setTimeout(() => setBusy(false), 1500);
              }}
            >
              Save (busy on click)
            </Button>
            <Button pressed={pressed} onClick={() => setPressed((p) => !p)}>
              Toggle {pressed ? 'on' : 'off'}
            </Button>
            <Button variant="ghost" icon="refresh" aria-label="Refresh" />
          </div>
        </Section>

        <Section id="badges" title="Badges and states">
          <div className="flex flex-wrap gap-2">
            {(['neutral', 'accent', 'ok', 'warn', 'danger', 'muted'] as const).map((t) => (
              <Badge key={t} tone={t}>
                {t}
              </Badge>
            ))}
          </div>
          <div className="flex flex-wrap gap-2">
            {Object.keys(STATE_STYLE).map((k) => (
              <StateBadge key={k} state={k} />
            ))}
          </div>
          <div className="flex flex-wrap gap-2">
            {Object.entries(BUCKET_META).map(([id, m]) => (
              <span key={id} className="inline-flex items-center gap-1 text-meta">
                <span
                  aria-hidden="true"
                  className="inline-grid h-4 w-4 place-items-center rounded-1 text-bg"
                  style={{ background: `var(--as-bucket-${m.hue})` }}
                >
                  {m.letter}
                </span>
                {m.label}
              </span>
            ))}
          </div>
        </Section>

        <Section id="fields" title="Fields, missing and stale values, tooltip, keys">
          <form
            ref={formRef}
            className="grid max-w-3xl grid-cols-1 gap-3 sm:grid-cols-3"
            onSubmit={(e) => {
              e.preventDefault();
              focusFirstInvalid(formRef.current);
            }}
          >
            <Field label="Ticker" hint="Upper case, e.g. ZBAA">
              <input defaultValue="ZBAA" />
            </Field>
            <Field label="Quantity" error="Enter a whole number above zero.">
              <input defaultValue="-3" inputMode="numeric" />
            </Field>
            <Field label="Side">
              <select defaultValue="buy">
                <option value="buy">Buy</option>
                <option value="sell">Sell</option>
              </select>
            </Field>
            <div>
              <Button type="submit">Check (focuses the first invalid field)</Button>
            </div>
          </form>
          <div className="flex flex-wrap items-center gap-4">
            <span>
              Missing: <Missing why="Warming up: needs 14 five-minute bars" />
            </span>
            <span>
              Stale: <Stale why="Last bar 3 minutes old">{price(12.34)}</Stale>
            </span>
            <Tooltip content="Relative volume against the time-of-day profile">
              <span className="underline decoration-dotted">RVOL</span>
            </Tooltip>
            <Keys keys={['g', 'd']} />
          </div>
        </Section>

        <Section id="feedback" title="Empty, error, loading, skeleton, dialog">
          <div className="grid gap-3 lg:grid-cols-2">
            <Empty title="No active run." action={<Button variant="primary">Start one in Lab</Button>}>
              The console has nothing to show until a paper run is started.
            </Empty>
            <ErrorBox error={apiError} onRetry={() => undefined} />
            <Loading />
            <Skeleton rows={3} />
          </div>
          <div>
            <Button onClick={() => setDialog(true)}>Open dialog</Button>
            <Dialog
              open={dialog}
              onClose={() => setDialog(false)}
              title="Delete the stored run?"
              actions={
                <>
                  <Button onClick={() => setDialog(false)}>Cancel</Button>
                  <Button variant="danger" onClick={() => setDialog(false)}>
                    Delete
                  </Button>
                </>
              }
            >
              <p className="m-0">This removes the run and its records. It cannot be undone.</p>
            </Dialog>
          </div>
        </Section>

        <Section id="table" title="Data table">
          <Tabs tabs={TABS} param="state" label="Table state" />
          {state === 'typical' && (
            <DataTable
              caption="Screener (fixture)"
              rows={rows}
              columns={columns}
              rowKey={(r) => r.ticker}
              rowLabel={(r) => r.ticker}
              selected={sel}
              onSelect={setSel}
              defaultSort="score:desc"
              filterable
              live
            />
          )}
          {state === 'empty' && (
            <DataTable
              caption="Screener (empty)"
              rows={[]}
              columns={columns}
              rowKey={(r) => r.ticker}
              empty={<Empty title="No candidates in this scan.">The next scan runs at the next 5-minute mark.</Empty>}
            />
          )}
          {state === 'loading' && (
            <DataTable
              caption="Screener (loading)"
              rows={undefined}
              loading
              columns={columns}
              rowKey={(r) => r.ticker}
            />
          )}
          {state === 'error' && (
            <DataTable
              caption="Screener (error)"
              rows={undefined}
              error={apiError}
              onRetry={() => undefined}
              columns={columns}
              rowKey={(r) => r.ticker}
            />
          )}
          {state === 'long' && (
            <DataTable caption="Screener (long labels)" rows={longRows} columns={columns} rowKey={(r) => r.ticker} />
          )}
        </Section>

        <Section id="charts" title="Charts">
          <Card
            title={`Price chart · ${sym?.ticker ?? ''} (1m)`}
            actions={
              <Button
                variant="ghost"
                onClick={() => {
                  if (!lastBar) return;
                  const t = new Date(Date.parse(lastBar.ts) + 60_000).toISOString();
                  chartRef.current?.update({
                    ...lastBar,
                    ts: t,
                    o: lastBar.c,
                    c: lastBar.c * 1.002,
                    h: lastBar.c * 1.003,
                    l: lastBar.c * 0.999,
                  });
                }}
              >
                Push a bar
              </Button>
            }
          >
            <PriceChart
              ref={chartRef}
              label={`${sym?.ticker} one-minute candles with VWAP, plan levels and bucket guides`}
              bars={bars}
              overlays={[{ id: 'vwap', label: 'VWAP', points: vwap, tone: 'accent' }]}
              priceLines={
                plan
                  ? [
                      { price: plan.ref_px, kind: 'entry' },
                      { price: plan.stop_px, kind: 'stop' },
                      { price: plan.targets[0]!.px, kind: 'target' },
                    ]
                  : []
              }
              markers={a.fills.slice(0, 4).map((x) => ({
                ts: x.ts,
                position: x.side === 'buy' ? 'belowBar' : 'aboveBar',
                shape: x.side === 'buy' ? 'arrowUp' : 'arrowDown',
                text: x.side,
                tone: x.side === 'buy' ? 'up' : 'down',
              }))}
              guides={['2025-01-14T15:30:00.000Z', '2025-01-14T16:30:00.000Z']}
              height={320}
            />
          </Card>
          <Card title="Equity">
            <EquityChart points={equity} label="Equity curve with drawdown (fixture)" height={200} />
          </Card>
          <div className="grid gap-3 lg:grid-cols-3">
            <Card title="Probability bars">
              <ul className="m-0 flex list-none flex-col gap-2 p-0">
                {probs.map((p, i) => (
                  // biome-ignore lint/suspicious/noArrayIndexKey: static examples
                  <li key={i}>
                    <ProbBar prob={p} width={100} label="P(target)" />
                  </li>
                ))}
              </ul>
            </Card>
            <Card title="Distribution of R">
              <Histogram
                bins={histogram(rValues, 10)}
                label="Distribution of trade R"
                format={(x) => rMultiple(x, 1)}
              />
            </Card>
            <Card title="Sparklines">
              <div className="flex flex-col gap-2">
                {rows.slice(0, 4).map((r) => (
                  <span key={r.ticker} className="flex items-center gap-2">
                    <span className="mono w-14">{r.ticker}</span>
                    <Sparkline values={r.spark} label={`${r.ticker} trend`} width={120} />
                  </span>
                ))}
                <Sparkline values={[]} label="No data" />
              </div>
            </Card>
          </div>
          <Card title="Reliability">
            <Reliability bins={reliabilityBins()} label="Reliability of stated P(target) (fixture)" />
          </Card>
          <Card title="Buckets">
            <ul className="m-0 flex list-none flex-col gap-2 p-0">
              {snap.buckets.map((b) => (
                <li key={b.id} className="grid grid-cols-[8rem_minmax(0,1fr)_6rem] items-center gap-2">
                  <span>{BUCKET_META[b.id].label}</span>
                  <BucketBar
                    used={b.used}
                    reserved={b.reserved}
                    envelope={b.envelope}
                    label={BUCKET_META[b.id].label}
                    hue={BUCKET_META[b.id].hue}
                    disabled={!b.enabled}
                  />
                  <span className="num text-meta">{money(b.envelope)}</span>
                </li>
              ))}
              <li className="grid grid-cols-[8rem_minmax(0,1fr)_6rem] items-center gap-2">
                <span>Overrun</span>
                <BucketBar used={9000} reserved={3000} envelope={10000} label="Overrun example" hue={4} />
                <span className="num text-meta">{money(10000)}</span>
              </li>
            </ul>
          </Card>
        </Section>

        <Section id="evidence" title="Evidence">
          <div className="grid gap-3 lg:grid-cols-2">
            <Card title={`Screener components · ${sym?.ticker ?? ''}`}>
              <EvidenceList items={sym?.components ?? []} label="Screener score components" />
            </Card>
            <Card title="Hypothesis evidence (stale)">
              <EvidenceList items={inf?.intraday[1]?.evidence ?? []} stale label="Trend-up evidence" />
            </Card>
            <Card title={`Risk checks · decision ${rejected?.id ?? ''}`}>
              <CheckList checks={rejected?.checks ?? []} />
            </Card>
            <Card title="Plan trail">
              <PlanTrail trail={trail} />
              <h3 className="m-0 mt-2 text-meta text-muted">Nothing reached</h3>
              <PlanTrail trail={null} />
            </Card>
            <Card title="Probability cells">
              <table className="as-table">
                <caption className="sr-only">Hypotheses</caption>
                <thead>
                  <tr>
                    <th scope="col">Hypothesis</th>
                    <th scope="col">Probability</th>
                  </tr>
                </thead>
                <tbody>
                  {(inf?.intraday ?? []).map((h) => (
                    <tr key={h.kind}>
                      <th scope="row" className="font-normal">
                        {h.kind.replace(/_/g, ' ')}
                      </th>
                      <td className="max-w-none">
                        <ProbCell prob={h.prob} label={h.kind} />
                      </td>
                    </tr>
                  ))}
                  <tr>
                    <th scope="row" className="font-normal">
                      missing
                    </th>
                    <td className="max-w-none">
                      <ProbCell prob={null} />
                    </td>
                  </tr>
                </tbody>
              </table>
            </Card>
            <Card title="Feature sample">
              <dl className="m-0 grid grid-cols-2 gap-x-4 gap-y-1 text-row">
                <dt className="text-muted">VWAP</dt>
                <dd className="m-0 num">{price(f?.intraday.vwap)}</dd>
                <dt className="text-muted">Gap</dt>
                <dd className="m-0 num">{pct(f?.intraday.gap_pct)}</dd>
                <dt className="text-muted">ADX (5m)</dt>
                <dd className="m-0 num">{f?.intraday.adx_5m ?? <Missing why="Not computed in fixtures" />}</dd>
                <dt className="text-muted">Equity</dt>
                <dd className="m-0 num">{money(snap.equity)}</dd>
              </dl>
            </Card>
          </div>
        </Section>

        <Section id="icons" title="Icons">
          <ul className="m-0 grid list-none grid-cols-[repeat(auto-fill,minmax(6rem,1fr))] gap-2 p-0">
            {ICON_NAMES.map((n) => (
              <li key={n} className="flex items-center gap-2 text-meta">
                <Icon name={n} className="h-5 w-5" />
                {n}
              </li>
            ))}
          </ul>
        </Section>
      </div>
    </div>
  );
}
