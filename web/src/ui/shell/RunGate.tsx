/**
 * One answer on every run-scoped screen when there is no active run: the page title and "No active run — start one
 * in Lab." with a link, instead of each panel failing on its own.
 */
import type { ReactNode } from 'react';
import { Link, useLocation } from 'react-router';
import { Empty, PageHeader } from '../kit.tsx';
import { useNoActiveRun } from './queries.ts';
import { withRun } from './screens.ts';

export function NoActiveRun({ children }: { children?: ReactNode }) {
  const loc = useLocation();
  return (
    <Empty title="No active run — start one in Lab." action={<Link to={withRun('/lab', loc.search)}>Open Lab</Link>}>
      {children}
    </Empty>
  );
}

/** Renders `children` unless the console is on the active run and there is none. */
export function RunGate({ title, why, children }: { title: string; why: string; children: ReactNode }) {
  const norun = useNoActiveRun();
  if (!norun) return children;
  return (
    <div>
      <PageHeader title={title} />
      <div className="px-4 pb-4">
        <NoActiveRun>{why}</NoActiveRun>
      </div>
    </div>
  );
}
