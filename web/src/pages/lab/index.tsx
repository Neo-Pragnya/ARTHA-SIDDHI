/**
 * Lab (docs/12 §6.7): runs (new paper run, open, compare two, delete), backtests (start, progress, report, sweeps,
 * paired comparison), the truth report and the case library (Examples). Tab (`tab`), report (`report`) and comparison (`compare`) live in the URL.
 */
import { useSearchParams } from 'react-router';
import { PageHeader, Tabs, useTab } from '../../ui/kit.tsx';
import { BacktestsTab } from './Backtests.tsx';
import { CompareView } from './Compare.tsx';
import { ExamplesTab } from './examples/ExamplesTab.tsx';
import { PairView } from './methods/PairView.tsx';
import { SweepView } from './methods/SweepView.tsx';
import { ReportView } from './Report.tsx';
import { RunsTab } from './Runs.tsx';
import { TruthTab } from './Truth.tsx';

const TABS = [
  { id: 'runs', label: 'Runs' },
  { id: 'backtests', label: 'Backtests' },
  { id: 'truth', label: 'Truth' },
  { id: 'examples', label: 'Examples' },
];

export default function LabPage() {
  const [sp] = useSearchParams();
  const tab = useTab(TABS);
  const report = sp.get('report');
  const compare = sp.get('compare');
  const sweep = sp.get('sweep');
  const pair = sp.get('pair');
  return (
    <div className="flex flex-col pb-6">
      <PageHeader
        title="Lab"
        subtitle="Runs, backtests, truth and examples — every result here is on the synthetic market."
      />
      <div className="flex min-w-0 flex-col gap-3 px-4">
        <Tabs tabs={TABS} label="Lab sections" />
        {tab === 'runs' && (compare ? <CompareView /> : <RunsTab />)}
        {tab === 'backtests' &&
          (report ? (
            <ReportView id={report} />
          ) : sweep ? (
            <SweepView id={sweep} />
          ) : pair ? (
            <PairView />
          ) : (
            <BacktestsTab />
          ))}
        {tab === 'truth' && <TruthTab />}
        {tab === 'examples' && <ExamplesTab />}
      </div>
    </div>
  );
}
