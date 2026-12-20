/**
 * Lab › Examples (docs/12 §6.7, WP-46 §6): the case library by group with search, and the selected case beside it.
 * Search (`cq`) and the selected case (`case`) live in the URL. In the list, `j`/`k` or the arrow keys move between
 * cases and Enter opens one (each case is a link, so Tab reaches them too).
 */
import { type KeyboardEvent, useMemo, useRef, useState } from 'react';
import { Link, useSearchParams } from 'react-router';
import { int } from '../../../lib/format.ts';
import { Badge, Button, Empty, ErrorBox, Field, Skeleton } from '../../../ui/kit.tsx';
import { CaseView } from './CaseView.tsx';
import { type CaseGroup, groupCases, neighbour, searchCases } from './model.ts';
import { useCases } from './queries.ts';

function LastMark({ last }: { last: boolean | null }) {
  if (last === null) return null;
  return last ? (
    <span className="text-meta text-ok" title="Passed when last run in this server">
      <span aria-hidden="true">✓</span>
      <span className="sr-only">passed</span>
    </span>
  ) : (
    <span className="text-meta text-danger" title="Failed when last run in this server">
      <span aria-hidden="true">✕</span>
      <span className="sr-only">failed</span>
    </span>
  );
}

function GroupList({
  groups,
  selected,
  href,
}: {
  groups: CaseGroup[];
  selected: string | null;
  href: (id: string) => string;
}) {
  return (
    <div className="flex flex-col gap-3">
      {groups.map((g) => (
        <section key={g.group} aria-labelledby={`grp-${g.group}`}>
          <h3 id={`grp-${g.group}`} className="m-0 flex items-baseline gap-2 text-row font-semibold">
            {g.group}
            <span className="tabular text-meta font-normal text-muted">
              {int(g.items.length)} case{g.items.length === 1 ? '' : 's'}
              {g.run > 0 ? ` · ${int(g.passed)} of ${int(g.run)} run passed` : ''}
            </span>
          </h3>
          {g.info && <p className="m-0 text-meta text-muted">{g.info}</p>}
          <ul className="m-0 mt-1 flex list-none flex-col p-0">
            {g.items.map((c) => {
              const on = c.id === selected;
              return (
                <li key={c.id}>
                  <Link
                    to={href(c.id)}
                    replace
                    data-case={c.id}
                    aria-current={on ? 'true' : undefined}
                    className={`flex items-start gap-2 rounded-1 px-2 py-1 text-row no-underline ${
                      on ? 'bg-accent-bg font-semibold text-text' : 'text-text hover:bg-surface-2'
                    }`}
                  >
                    {on && <span aria-hidden="true">▸</span>}
                    <span className="flex min-w-0 flex-1 flex-col">
                      <span className="mono truncate text-meta text-muted">{c.id}</span>
                      <span className="break-words">{c.title}</span>
                    </span>
                    {c.level === 'unit' && <Badge tone="warn">unit</Badge>}
                    <LastMark last={c.last_passed} />
                  </Link>
                </li>
              );
            })}
          </ul>
        </section>
      ))}
    </div>
  );
}

export function ExamplesTab() {
  const [sp, setSp] = useSearchParams();
  const list = useCases();
  // The field keeps its own text (a router update renders in a transition, so binding the input to the URL would drop
  // fast keystrokes); the URL follows it.
  const [q, setQText] = useState(() => sp.get('cq') ?? '');
  const selected = sp.get('case');
  const listRef = useRef<HTMLElement>(null);
  const groups = useMemo(() => groupCases(searchCases(list.data ?? [], q)), [list.data, q]);
  const shown = groups.reduce((n, g) => n + g.items.length, 0);
  const href = (id: string) => {
    const next = new URLSearchParams(sp);
    next.set('case', id);
    return `?${next.toString()}`;
  };
  const setQ = (v: string) => {
    setQText(v);
    const next = new URLSearchParams(window.location.search);
    if (v) next.set('cq', v);
    else next.delete('cq');
    setSp(next, { replace: true });
  };
  const onKey = (e: KeyboardEvent) => {
    if ((e.target as HTMLElement).tagName === 'INPUT') return;
    const dir = e.key === 'j' || e.key === 'ArrowDown' ? 1 : e.key === 'k' || e.key === 'ArrowUp' ? -1 : 0;
    if (!dir) return;
    const cur = (document.activeElement as HTMLElement | null)?.dataset.case ?? selected;
    const id = neighbour(groups, cur ?? null, dir);
    if (!id) return;
    e.preventDefault();
    listRef.current?.querySelector<HTMLElement>(`[data-case="${id}"]`)?.focus();
  };
  return (
    <div className="grid min-w-0 gap-4 xl:grid-cols-[var(--as-inspector-w)_minmax(0,1fr)]">
      <div className="flex min-w-0 flex-col gap-2">
        <Field label="Search cases" hint="Words in the id, title, rule or covered members">
          <input type="search" value={q} onChange={(e) => setQ(e.target.value)} placeholder="stop gap, risk, orb…" />
        </Field>
        <p className="m-0 text-meta text-muted" data-testid="cases-count">
          {list.data
            ? `Showing ${int(shown)} of ${int(list.total ?? list.data.length)} cases${q ? ` matching “${q}”` : ''}`
            : ' '}
        </p>
        {list.hasMore && (
          <Button variant="ghost" busy={list.loadingMore} busyLabel="Loading…" onClick={list.loadMore}>
            Load more cases
          </Button>
        )}
        {list.isPending ? (
          <Skeleton rows={10} />
        ) : list.error ? (
          <ErrorBox title="Could not load the cases." error={list.error} onRetry={() => void list.refetch()} />
        ) : groups.length === 0 ? (
          <Empty title={q ? `No case matches “${q}”.` : 'No cases.'}>
            {q ? 'Try fewer words.' : 'The server reads the case library from artha --cases <dir> (default cases).'}
          </Empty>
        ) : (
          <nav
            ref={listRef}
            onKeyDown={onKey}
            className="max-h-[40vh] overflow-y-auto pr-1 xl:max-h-[calc(100vh-var(--as-bar-h)*6)]"
            aria-label="Cases by group"
          >
            <GroupList groups={groups} selected={selected} href={href} />
          </nav>
        )}
      </div>
      <div className="min-w-0">
        {selected ? (
          <CaseView key={selected} id={selected} />
        ) : (
          <Empty title="Choose a case.">
            A case is a small scripted run with stated expectations: run it to see each expectation met or not with the
            observed value, or step through it in the Desk.
          </Empty>
        )}
      </div>
    </div>
  );
}
