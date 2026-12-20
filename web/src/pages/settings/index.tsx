/**
 * Settings (docs/12 §6.8): read-only policy, strategies and model configuration of the active run (or `?run=`) with
 * versions, the config hash and differences from the defaults; strategy switches (commands); appearance; shortcuts.
 * The tab lives in the URL (`tab`).
 */
import type { ReactNode } from 'react';
import { ApiError, useRunId } from '../../lib/api.ts';
import { int, num } from '../../lib/format.ts';
import { CURRENT } from '../../lib/keys.ts';
import { isExercise } from '../../lib/notice.ts';
import { usePolicy } from '../../lib/queries.ts';
import type { RunInfo } from '../../lib/types.ts';
import { BucketMark } from '../../ui/BucketMark.tsx';
import { Badge, Card, ErrorBox, PageHeader, Skeleton, StateBadge, Tabs, useTab } from '../../ui/kit.tsx';
import { useReadOnly } from '../../ui/shell/queries.ts';
import { NoActiveRun } from '../../ui/shell/RunGate.tsx';
import { useRun } from '../evaluation/queries.ts';
import { useDefaults } from '../lab/queries.ts';
import { AppearancePanel, ShortcutList } from './Appearance.tsx';
import { ConfigTable } from './ConfigTable.tsx';
import { bucketRows, configRows } from './model.ts';
import { StrategiesPanel } from './Strategies.tsx';

const TABS = [
  { id: 'policy', label: 'Policy' },
  { id: 'strategies', label: 'Strategies' },
  { id: 'models', label: 'Models and market' },
  { id: 'appearance', label: 'Appearance' },
  { id: 'shortcuts', label: 'Shortcuts' },
];

function RunFacts({ info }: { info: RunInfo }) {
  const c = info.config;
  const facts: [string, ReactNode][] = [
    [
      'Run',
      <span key="run" className="mono">
        {c.id}
      </span>,
    ],
    ['Status', <StateBadge key="status" state={info.status} />],
    [
      'Mode',
      `${c.mode} · seed ${int(c.seed)} · ${int(c.sessions)} sessions · burn-in ${int(c.burn_in_sessions)} session${c.burn_in_sessions === 1 ? '' : 's'}`,
    ],
    ...(isExercise(c)
      ? ([
          [
            'Exercise',
            <span key="exercise" className="flex flex-wrap items-center gap-2" data-testid="settings-exercise">
              <Badge tone="danger">EXERCISE</Badge>
              <span>
                edge floor {num(c.strategies.min_edge_r, 2)} R ·{' '}
                {c.policy.kelly_enabled ? 'Kelly sizing on' : 'fixed-fraction sizing'}
              </span>
            </span>,
          ],
        ] as [string, ReactNode][])
      : []),
    [
      'Versions',
      `policy v${c.policy.version} · exec v${c.policy.exec.version} · strategies v${c.strategies.version} · models v${c.siddhi.version} · market v${c.market.version}`,
    ],
  ];
  return (
    <dl className="m-0 grid min-w-0 gap-x-4 gap-y-1 text-row sm:grid-cols-[max-content_1fr]">
      {facts.map(([k, v]) => (
        <div key={k} className="contents">
          <dt className="text-muted">{k}</dt>
          <dd className="m-0 min-w-0">{v}</dd>
        </div>
      ))}
      <dt className="text-muted">Config hash</dt>
      <dd className="m-0 min-w-0 break-all mono" data-testid="config-hash">
        {c.config_hash}
      </dd>
    </dl>
  );
}

function PolicyTab({ run, info }: { run: string; info: RunInfo }) {
  const policy = usePolicy(run);
  const defaults = useDefaults();
  if (policy.error) return <ErrorBox error={policy.error} onRetry={() => void policy.refetch()} />;
  if (!policy.data) return <Skeleton rows={10} />;
  const p = policy.data;
  const d = defaults.data?.policy ?? null;
  return (
    <div className="flex min-w-0 flex-col gap-3">
      <Card title={`Buckets${p.illustrative_buckets ? ' · illustrative weights' : ''}`}>
        <table className="as-table">
          <caption className="sr-only">Buckets</caption>
          <thead>
            <tr>
              <th scope="col">Bucket</th>
              <th scope="col">Window</th>
              <th scope="col" className="text-right">
                Weight
              </th>
              <th scope="col">Enabled</th>
              <th scope="col">New entries</th>
              <th scope="col">Entry cutoff</th>
            </tr>
          </thead>
          <tbody>
            {bucketRows(p).map((b) => (
              <tr key={b.id}>
                <th scope="row" className="font-normal text-text">
                  <BucketMark bucket={b.id} />
                </th>
                <td className="tabular">{b.window}</td>
                <td className="num">{b.weight}</td>
                <td>
                  <StateBadge state={b.enabled ? 'enabled' : 'disabled'} />
                </td>
                <td>{b.entries}</td>
                <td>{b.cutoff}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </Card>
      <div className="grid min-w-0 items-start gap-3 xl:grid-cols-2">
        <Card title={`Limits and gates · policy v${p.version}`}>
          <ConfigTable rows={configRows(p, d, ['buckets', 'exec'])} caption="Policy limits" />
        </Card>
        <Card title={`Execution costs · exec v${p.exec.version}`}>
          <ConfigTable rows={configRows(p.exec, d?.exec)} caption="Execution configuration" />
          <p className="m-0 mt-2 text-meta text-muted">
            Starting cash {configRows({ starting_cash: info.config.starting_cash })[0]?.value} · paper fills only.
          </p>
        </Card>
      </div>
    </div>
  );
}

function ModelsTab({ info }: { info: RunInfo }) {
  const defaults = useDefaults();
  const d = defaults.data;
  const c = info.config;
  return (
    <div className="grid min-w-0 items-start gap-3 xl:grid-cols-3">
      <Card title={`Inference (Siddhi) · v${c.siddhi.version}`}>
        <ConfigTable rows={configRows(c.siddhi, d?.siddhi)} caption="Inference configuration" />
      </Card>
      <Card title={`Synthetic market · v${c.market.version}`}>
        <ConfigTable rows={configRows(c.market, d?.market, ['future_splice'])} caption="Market configuration" />
      </Card>
      <Card title={`Strategy rules · v${c.strategies.version}`}>
        <ConfigTable rows={configRows(c.strategies, d?.strategies)} caption="Strategy rules" />
      </Card>
    </div>
  );
}

export default function SettingsPage() {
  const run = useRunId();
  const tab = useTab(TABS);
  const info = useRun(run);
  const readOnly = useReadOnly();
  const needsRun = tab === 'policy' || tab === 'strategies' || tab === 'models';
  const norun = info.error instanceof ApiError && info.error.status === 404 && run === CURRENT;

  return (
    <div className="flex flex-col pb-6">
      <PageHeader
        title="Settings"
        subtitle={
          readOnly
            ? 'Stored run: read-only.'
            : 'The active run’s configuration is read-only; strategy switches are commands.'
        }
      />
      <div className="flex min-w-0 flex-col gap-3 px-4">
        {info.data && (
          <Card>
            <RunFacts info={info.data} />
          </Card>
        )}
        <Tabs tabs={TABS} label="Settings sections" />
        {needsRun && norun && <NoActiveRun>Appearance and shortcuts work without a run.</NoActiveRun>}
        {needsRun && !norun && info.error ? <ErrorBox error={info.error} onRetry={() => void info.refetch()} /> : null}
        {needsRun && !info.data && !info.error && <Skeleton rows={10} />}
        {tab === 'policy' && info.data && <PolicyTab run={run} info={info.data} />}
        {tab === 'strategies' && info.data && (
          <Card title="Strategies">
            <StrategiesPanel run={run} readOnly={readOnly} />
          </Card>
        )}
        {tab === 'models' && info.data && <ModelsTab info={info.data} />}
        {tab === 'appearance' && (
          <Card title="Appearance">
            <AppearancePanel />
          </Card>
        )}
        {tab === 'shortcuts' && (
          <Card title="Keyboard shortcuts">
            <ShortcutList />
          </Card>
        )}
      </div>
    </div>
  );
}
