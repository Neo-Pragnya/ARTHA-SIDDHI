/**
 * Portfolio (docs/12 §6.4): cash with its settlement rules, exposure against the policy limits, bucket envelopes,
 * positions and the cash ledger. Query string: `kind` (ledger filter) and the tables' `psort`/`pn`, `lsort`/`lq`/`ln`.
 */

import { useQueryClient } from '@tanstack/react-query';
import { useMemo, useState } from 'react';
import { useRunId } from '../../lib/api.ts';
import { moneySigned, pctSigned } from '../../lib/format.ts';
import { runScope } from '../../lib/keys.ts';
import { useChannels } from '../../lib/live.ts';
import { pagingOf } from '../../lib/paged.ts';
import { usePolicy, usePositions, useSymbolIndex } from '../../lib/queries.ts';
import { formatTime } from '../../lib/time.ts';
import { Badge, Card, PageHeader } from '../../ui/kit.tsx';
import { useClock, usePortfolio, useReadOnly } from '../../ui/shell/queries.ts';
import { RunGate } from '../../ui/shell/RunGate.tsx';
import { usePlans } from '../plans/queries.ts';
import { BucketsCard } from './Buckets.tsx';
import { equityAtOpen, ledgerRows, positionRows } from './model.ts';
import { useClosePosition, useLedger } from './queries.ts';
import { CashCard, ExposureCard } from './Summary.tsx';
import { LedgerTable, PositionsTable } from './Tables.tsx';

const CHANNELS = ['portfolio', 'quotes', 'orders', 'trades'] as const;

function PortfolioScreen() {
  useChannels(CHANNELS);
  const { portfolio, error: pfError } = usePortfolio();
  const { clock } = useClock();
  const readOnly = useReadOnly();
  const policy = usePolicy().data;
  const symbols = useSymbolIndex();
  const positionsQ = usePositions();
  const ledgerQ = useLedger();
  const plansQ = usePlans();
  const close = useClosePosition();
  const [closing, setClosing] = useState<string | null>(null);
  const qc = useQueryClient();
  const run = useRunId();

  const planR = useMemo(() => new Map((plansQ.data ?? []).map((p) => [p.id, p.r_per_share])), [plansQ.data]);
  const positions = useMemo(
    () => (positionsQ.data ? positionRows(positionsQ.data, symbols, planR, clock?.now) : undefined),
    [positionsQ.data, symbols, planR, clock?.now],
  );
  const ledger = useMemo(() => (ledgerQ.data ? ledgerRows(ledgerQ.data) : undefined), [ledgerQ.data]);
  const dayPct = portfolio && equityAtOpen(portfolio) > 0 ? portfolio.day_pnl / equityAtOpen(portfolio) : null;

  return (
    <div className="flex flex-col gap-3 pb-4">
      <PageHeader
        title="Portfolio"
        subtitle={
          portfolio
            ? `As of ${formatTime(portfolio.as_of, { seconds: true })} · day ${moneySigned(portfolio.day_pnl, 2)} (${pctSigned(dayPct, 2)}) · realised ${moneySigned(portfolio.realized_day, 2)} · unrealised ${moneySigned(portfolio.unrealized, 2)}. Synthetic market, paper account.`
            : 'Cash, exposure, buckets, positions and the ledger. Synthetic market, paper account.'
        }
        actions={
          portfolio?.kill.type === 'engaged' ? (
            <Badge tone="danger">⛔ KILL SWITCH ENGAGED: {portfolio.kill.reason}</Badge>
          ) : undefined
        }
      />
      <div className="grid grid-cols-1 gap-3 px-4 xl:grid-cols-2">
        <CashCard
          snapshot={portfolio}
          error={pfError}
          onRetry={() => void qc.refetchQueries({ queryKey: runScope(run, 'portfolio') })}
        />
        <ExposureCard snapshot={portfolio} positions={positions} policy={policy} error={pfError} />
      </div>
      <div className="px-4">
        <BucketsCard
          buckets={portfolio?.buckets}
          windows={policy?.buckets}
          current={clock?.bucket}
          equity={portfolio ? equityAtOpen(portfolio) : null}
          illustrative={policy?.illustrative_buckets}
        />
      </div>
      <div className="px-4">
        <Card title="Positions">
          <PositionsTable
            rows={positions}
            loading={positionsQ.isPending}
            fetching={positionsQ.isFetching}
            error={positionsQ.error}
            onRetry={() => void positionsQ.refetch()}
            readOnly={readOnly}
            closing={closing}
            onClose={(t) => {
              setClosing(t);
              close.mutate(t, { onSettled: () => setClosing(null) });
            }}
          />
        </Card>
      </div>
      <div className="px-4">
        <Card title="Cash ledger">
          <LedgerTable
            rows={ledger}
            symbols={symbols}
            loading={ledgerQ.isPending}
            fetching={ledgerQ.isFetching}
            error={ledgerQ.error}
            onRetry={() => void ledgerQ.refetch()}
            paging={pagingOf(ledgerQ)}
          />
        </Card>
      </div>
    </div>
  );
}

export default function PortfolioPage() {
  return (
    <RunGate title="Portfolio" why="Portfolio shows the active paper run's cash, buckets and positions.">
      <PortfolioScreen />
    </RunGate>
  );
}
