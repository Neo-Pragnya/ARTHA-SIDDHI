/**
 * The global bar (docs/12 §4): brand, environment and run, transport, virtual clock in ET, bucket, headline
 * portfolio figures from the `portfolio` channel, kill switch (confirmed), theme and command menu.
 */
import { useState } from 'react';
import { acceptsClock, endedText } from '../../lib/adapt/clock.ts';
import { change, money, moneySigned, pct } from '../../lib/format.ts';
import { toggleTheme, useTheme } from '../../lib/theme.ts';
import { formatClock } from '../../lib/time.ts';
import { Button, Dialog, Field, StateBadge } from '../kit.tsx';
import { useUi } from '../store.ts';
import { BucketChip } from './BucketChip.tsx';
import { useClock, useKillSwitch, usePortfolio, useReadOnly } from './queries.ts';
import { RunBadge } from './RunBadge.tsx';
import { TransportControls } from './TransportControls.tsx';

function KillSwitch() {
  const { portfolio } = usePortfolio();
  const { clock } = useClock();
  const readOnly = useReadOnly() || !acceptsClock(clock?.status);
  const kill = useKillSwitch();
  const [open, setOpen] = useState(false);
  const [reason, setReason] = useState('');
  const engaged = portfolio?.kill.type === 'engaged';
  const confirm = () =>
    kill.mutate(
      { engage: !engaged, reason: reason.trim() || 'manual' },
      {
        onSuccess: () => {
          setOpen(false);
          setReason('');
        },
      },
    );
  return (
    <>
      {engaged && <StateBadge state="engaged" label="KILL ENGAGED" />}
      <Button
        variant={engaged ? 'secondary' : 'danger'}
        icon="kill"
        disabled={readOnly || !portfolio}
        onClick={() => setOpen(true)}
        data-testid="kill-switch"
      >
        {engaged ? 'Re-arm' : 'Kill'}
      </Button>
      <Dialog
        open={open}
        onClose={() => setOpen(false)}
        title={engaged ? 'Re-arm the kill switch?' : 'Engage the kill switch?'}
        actions={
          <>
            <Button onClick={() => setOpen(false)}>Cancel</Button>
            <Button
              variant={engaged ? 'primary' : 'danger'}
              busy={kill.isPending}
              busyLabel="Sending…"
              onClick={confirm}
            >
              {engaged ? 'Re-arm' : 'Engage kill switch'}
            </Button>
          </>
        }
      >
        <div className="flex flex-col gap-3">
          <p className="m-0">
            {engaged
              ? 'New entries will be allowed again under the policy.'
              : 'No new entries will be made and, under the policy, open paper positions are closed at market. Exits are never blocked.'}
          </p>
          <Field label="Reason (recorded with the command)">
            <input value={reason} onChange={(e) => setReason(e.target.value)} placeholder="manual" />
          </Field>
          {kill.isError && <p className="m-0 text-danger">{String((kill.error as Error).message)}</p>}
        </div>
      </Dialog>
    </>
  );
}

function Figures() {
  const { portfolio: p } = usePortfolio();
  const dayPct = p ? p.day_pnl / Math.max(1, p.equity - p.day_pnl) : null;
  return (
    <dl className="m-0 hidden items-center gap-4 text-row xl:flex" data-testid="portfolio-figures">
      <div className="flex gap-1">
        <dt className="text-muted">Equity</dt>
        <dd className="m-0 tabular font-semibold">{money(p?.equity)}</dd>
      </div>
      <div className="flex gap-1">
        <dt className="text-muted">Day</dt>
        <dd
          className={`m-0 tabular ${dayPct === null ? '' : dayPct > 0 ? 'text-up' : dayPct < 0 ? 'text-down' : ''}`}
          title={p ? `${moneySigned(p.day_pnl, 2)} today` : undefined}
        >
          {change(dayPct, 2)}
        </dd>
      </div>
      <div className="flex gap-1">
        <dt className="text-muted">DD</dt>
        <dd className="m-0 tabular">{pct(p?.drawdown)}</dd>
      </div>
    </dl>
  );
}

export function GlobalBar() {
  const { clock } = useClock();
  const readOnly = useReadOnly();
  const { theme } = useTheme();
  const setCommandOpen = useUi((s) => s.setCommandOpen);
  return (
    <header
      className={`z-sticky flex min-h-[var(--as-bar-h)] flex-wrap items-center gap-x-4 gap-y-1 border-b border-border px-3 py-1 ${readOnly ? 'bg-warn-bg' : 'bg-surface'}`}
    >
      <span className="flex items-center gap-2 font-semibold tracking-wide whitespace-nowrap">
        <span aria-hidden="true" className="inline-block h-3 w-3 rounded-1 bg-accent" />
        <span className="sr-only 2xl:not-sr-only">ARTHA SIDDHI</span>
      </span>
      <RunBadge />
      {/* Once the run has ended the clock takes no commands (409): its status replaces the transport. */}
      {clock && !acceptsClock(clock.status) ? (
        <span title={endedText(clock.status) ?? undefined} data-testid="run-ended">
          <StateBadge state={clock.status} />
        </span>
      ) : (
        <TransportControls />
      )}
      <span className="flex items-baseline gap-1 whitespace-nowrap">
        <span className="sr-only text-meta text-muted 2xl:not-sr-only">Virtual</span>
        <time className="tabular font-semibold" dateTime={clock?.now ?? undefined} data-testid="virtual-clock">
          {formatClock(clock?.now)}
        </time>
      </span>
      <BucketChip bucket={clock?.bucket} />
      <span className="flex-1" />
      <Figures />
      <KillSwitch />
      <Button
        variant="ghost"
        icon={theme === 'dark' ? 'sun' : 'moon'}
        aria-label={theme === 'dark' ? 'Use the light theme' : 'Use the dark theme'}
        onClick={toggleTheme}
        data-testid="theme-toggle"
      />
      <Button
        variant="ghost"
        icon="command"
        aria-label="Open the command menu"
        title="Command menu (⌘K)"
        onClick={() => setCommandOpen(true)}
      />
    </header>
  );
}
