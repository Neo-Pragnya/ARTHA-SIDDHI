/**
 * Plans (docs/12 §6.3): every plan of the day as a pipeline table with a status filter, and the selected plan's
 * trail in the inspector; a second tab lists the abstentions. All view state is in the query string: `tab`,
 * `shadow` (`shadow` or `all`; Real by default), `status`, `strategy`, `bucket`, `day` (`all` for every session),
 * `plan` (selection), and the table's `sort`/`q`/`n`. The server filters by `shadow=` and `day=`.
 */

import { useMemo, useRef } from 'react';
import { useSearchParams } from 'react-router';
import { codeText, int } from '../../lib/format.ts';
import { useChannels } from '../../lib/live.ts';
import { pagingOf } from '../../lib/paged.ts';
import { parseId } from '../../lib/plan.ts';
import { usePolicy, useSymbolIndex } from '../../lib/queries.ts';
import { formatDay } from '../../lib/time.ts';
import type { BucketId } from '../../lib/types.ts';
import { BUCKET_META } from '../../ui/buckets.ts';
import { FilterBar, UrlSelect } from '../../ui/filters.tsx';
import { InspectorPane, InspectorToggle, useInspectorDrawer } from '../../ui/inspector.tsx';
import { PageHeader, Tabs, useTab } from '../../ui/kit.tsx';
import { useClock } from '../../ui/shell/queries.ts';
import { RunGate } from '../../ui/shell/RunGate.tsx';
import { useUrlSelection } from '../../ui/table/DataTable.tsx';
import { AbstentionsView } from './Abstentions.tsx';
import {
  isShadow,
  PIPELINE,
  parseShadowView,
  parseStatus,
  plansOfScope,
  SHADOW_QUERY,
  SHADOW_STATUSES,
  statusCounts,
  strategiesOf,
} from './model.ts';
import { PlansTable } from './PlansList.tsx';
import { useAbstentions, usePlans, usePlanTrail, usePlanTrails } from './queries.ts';
import { TrailPanel } from './Trail.tsx';

const TABS = [
  { id: 'plans', label: 'Plans' },
  { id: 'abstentions', label: 'Abstentions' },
];

/** Statuses joined into the pipeline: Proposed → Sized → Approved / Rejected → Working → Open → Closed / Expired. */
const BEFORE: Partial<Record<string, string>> = {
  sized: '→',
  approved: '→',
  rejected: '/',
  working: '→',
  open: '→',
  closed: '→',
  expired: '/',
  cancelled: '/',
};

const CHANNELS = ['plans', 'orders', 'decisions', 'trades'] as const;

function PlansScreen() {
  useChannels(CHANNELS);
  const [sp] = useSearchParams();
  const tab = useTab(TABS);
  const { clock } = useClock();
  const allDays = sp.get('day') === 'all';
  const day = allDays ? null : (clock?.day ?? null);
  const shadowView = parseShadowView(sp.get('shadow'));
  const plansQ = usePlans(SHADOW_QUERY[shadowView], day);
  const abstQ = useAbstentions(day);
  const policy = usePolicy().data;
  const symbols = useSymbolIndex();
  const strategy = sp.get('strategy');
  const bucket = sp.get('bucket') as BucketId | null;
  const status = parseStatus(sp.get('status'));

  const scope = useMemo(
    () => plansOfScope(plansQ.data ?? [], { strategy, bucket, day: null }),
    [plansQ.data, strategy, bucket],
  );
  const counts = useMemo(() => statusCounts(scope), [scope]);
  const visible = useMemo(
    () => (plansQ.data ? scope.filter((p) => !status || p.status === status) : undefined),
    [plansQ.data, scope, status],
  );
  // Only shadow plans need their trail in the list: their resolution is there (real plans carry qty and binding).
  const trailIds = useMemo(() => (visible ?? []).filter(isShadow).map((p) => p.id), [visible]);
  const trails = usePlanTrails(trailIds);
  const abstentions = useMemo(
    () => abstQ.data?.filter((a) => !strategy || a.strategy.id === strategy),
    [abstQ.data, strategy],
  );

  const [sel, setSel] = useUrlSelection('plan');
  const selId = parseId(sel);
  const trailQ = usePlanTrail(selId);
  const trailHeading = useRef<HTMLHeadingElement>(null);
  const drawer = useInspectorDrawer();

  const strategies = useMemo(
    () => strategiesOf([...(plansQ.data ?? []), ...(abstQ.data ?? [])]),
    [plansQ.data, abstQ.data],
  );
  const scopeText = day ? formatDay(day) : 'all sessions';

  return (
    <div className="flex flex-col xl:h-full xl:min-h-0">
      <PageHeader
        title="Plans"
        subtitle={`Every plan of ${scopeText}, its trail, and the abstentions. Synthetic market.`}
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <UrlSelect
              param="strategy"
              label="Strategy"
              allLabel="All strategies"
              options={strategies.map((s) => ({ value: s, label: s }))}
            />
            <UrlSelect
              param="bucket"
              label="Bucket"
              allLabel="All buckets"
              options={(Object.keys(BUCKET_META) as BucketId[]).map((b) => ({
                value: b,
                label: BUCKET_META[b].label,
              }))}
            />
            <UrlSelect param="day" label="Day" allLabel="Today" options={[{ value: 'all', label: 'All sessions' }]} />
          </div>
        }
      />
      <div className="px-4">
        <Tabs
          label="Plans views"
          tabs={[
            { id: 'plans', label: 'Plans', count: plansQ.data ? scope.length : undefined },
            { id: 'abstentions', label: 'Abstentions', count: abstentions?.length },
          ]}
        />
      </div>
      {tab === 'abstentions' ? (
        <AbstentionsView
          list={abstentions}
          planCount={scope.length}
          symbols={symbols}
          loading={abstQ.isPending}
          fetching={abstQ.isFetching}
          error={abstQ.error}
          onRetry={() => void abstQ.refetch()}
          paging={pagingOf(abstQ)}
        />
      ) : (
        <div className="flex min-h-0 flex-1 flex-col xl:flex-row">
          <div className="flex min-w-0 flex-1 flex-col gap-3 px-4 py-3 xl:overflow-y-auto">
            <div className="flex flex-wrap items-center gap-3">
              <FilterBar
                param="shadow"
                label="Real or shadow plans"
                options={[
                  { id: 'real', label: 'Real' },
                  { id: 'shadow', label: 'Shadow' },
                  { id: 'all', label: 'All' },
                ]}
              />
              <span aria-hidden="true" className="text-border">
                │
              </span>
              <FilterBar
                param="status"
                label="Filter plans by status"
                options={[
                  { id: 'all', label: 'All', count: plansQ.data ? scope.length : undefined },
                  ...PIPELINE.filter((s) => (s !== 'cancelled' && !SHADOW_STATUSES.has(s)) || counts[s] > 0).map(
                    (s) => ({
                      id: s,
                      label: codeText(s).replace(/^\w/, (c) => c.toUpperCase()),
                      count: plansQ.data ? counts[s] : undefined,
                      before: BEFORE[s],
                    }),
                  ),
                ]}
              />
              {selId !== null && <InspectorToggle drawer={drawer}>Show trail of plan {selId}</InspectorToggle>}
            </div>
            <PlansTable
              plans={visible}
              symbols={symbols}
              trails={trails}
              loading={plansQ.isPending}
              fetching={plansQ.isFetching}
              error={plansQ.error}
              onRetry={() => void plansQ.refetch()}
              paging={pagingOf(plansQ)}
              selected={sel}
              onSelect={(k) => {
                setSel(k);
                if (k !== null) drawer.show();
              }}
              onOpen={() => {
                drawer.show();
                requestAnimationFrame(() => trailHeading.current?.focus());
              }}
              emptyText={
                scope.length > 0
                  ? {
                      title: `No ${status ? codeText(status) : ''} plans.`,
                      body: `${int(scope.length)} plans of ${scopeText} have other statuses; choose All to see them.`,
                    }
                  : {
                      title:
                        shadowView === 'shadow'
                          ? `No shadow plans for ${scopeText}.`
                          : shadowView === 'all'
                            ? `No plans or shadow plans for ${scopeText} yet.`
                            : `No plans for ${scopeText} yet.`,
                      body:
                        shadowView === 'shadow'
                          ? 'A shadow plan is a well-formed setup that failed the edge rule or the per-scan cap; it is tracked for calibration and never traded.'
                          : 'Strategies propose plans at each scan in an enabled bucket. Choose Shadow to see setups kept for calibration; the Abstentions tab shows why setups were not proposed.',
                    }
              }
            />
          </div>
          <InspectorPane label="Plan trail" drawer={drawer}>
            <TrailPanel
              ref={trailHeading}
              planId={selId}
              trail={trailQ.data}
              loading={trailQ.isPending}
              error={trailQ.error}
              onRetry={() => void trailQ.refetch()}
              symbols={symbols}
              policy={policy}
            />
          </InspectorPane>
        </div>
      )}
    </div>
  );
}

export default function PlansPage() {
  return (
    <RunGate
      title="Plans"
      why="Plans lists the active paper run's plans and abstentions; a stored run's are reached from Lab."
    >
      <PlansScreen />
    </RunGate>
  );
}
