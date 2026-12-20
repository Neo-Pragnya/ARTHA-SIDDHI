/**
 * The trail of one plan (docs/12 §6.3), the console's main debugging view: what was planned and why, why this size
 * (every bound, the binding one marked), why approved or rejected (every check against its limit, failed first,
 * with what each code means), then orders, fills and the trade.
 */
import { forwardRef } from 'react';
import { Link, useLocation } from 'react-router';
import { useRunId } from '../../lib/api.ts';
import { codeText, int, money, moneySigned, num, price, prob as probText, rMultiple } from '../../lib/format.ts';
import { entryPrice } from '../../lib/plan.ts';
import { formatDateTime, formatDuration, formatTime } from '../../lib/time.ts';
import type { PlanTrailResponse, Policy, SymbolInfo } from '../../lib/types.ts';
import { BucketMark } from '../../ui/BucketMark.tsx';
import { ProbBar } from '../../ui/charts/svg.tsx';
import { CheckList } from '../../ui/evidence/CheckList.tsx';
import { calibrationFacts } from '../../ui/evidence/calibration.ts';
import { EvidenceList } from '../../ui/evidence/EvidenceList.tsx';
import { checkLabel, RISK_CODE_MEANING } from '../../ui/evidence/model.ts';
import { PlanTrail } from '../../ui/evidence/PlanTrail.tsx';
import { type Fact, Facts, InspectorSection as Section } from '../../ui/inspector.tsx';
import { Badge, Empty, ErrorBox, Skeleton, StateBadge } from '../../ui/kit.tsx';
import { useCalibration } from '../evaluation/queries.ts';
import { orderKindText, relationText } from '../orders/model.ts';
import {
  ABSTAIN_MEANING,
  BOUND_LABEL,
  entryText,
  hrefWithRun,
  isShadow,
  missingStepText,
  rewardRisk,
  sizingNotes,
  sizingRows,
  targetText,
  trailOrders,
} from './model.ts';

function Note({ tone, children }: { tone: 'muted' | 'warn'; children: string }) {
  return (
    <p className={`m-0 text-meta ${tone === 'warn' ? 'font-semibold text-warn' : 'text-muted'}`}>
      {tone === 'warn' && <span aria-hidden="true">⚠ </span>}
      {children}
    </p>
  );
}

function PlanSection({ t, sym }: { t: PlanTrailResponse; sym: SymbolInfo | undefined }) {
  const p = t.plan;
  const calibration = useCalibration(useRunId());
  const offset = calibration.data?.by_strategy.find((x) => x.id === p.strategy.id) ?? null;
  const calib = calibrationFacts(p, offset);
  const o = p.outcome;
  const pt = probText(o.p_target);
  const tick = sym?.tick;
  const rr = rewardRisk(p);
  const facts: Fact[] = [
    { label: 'Strategy', value: <span className="mono">{`${p.strategy.id} v${p.strategy.version}`}</span> },
    { label: 'Bucket', value: <BucketMark bucket={p.bucket} /> },
    { label: 'Thesis', value: codeText(p.thesis) },
    { label: 'Side', value: p.side },
    { label: 'Entry', value: entryText(p.entry, tick), numeric: true },
    { label: 'Reference', value: price(p.ref_px, tick), numeric: true },
    { label: 'Stop', value: price(p.stop_px, tick), numeric: true },
    { label: 'Target', value: targetText(p.targets, tick), numeric: true },
    { label: 'R per share', value: price(p.r_per_share, tick), numeric: true },
    { label: 'Cost per share', value: price(p.est_cost_per_share, tick), numeric: true },
    { label: 'Reward : risk', value: rr === null ? '—' : `${num(rr, 2)} : 1`, numeric: true },
    { label: 'Expiry', value: formatTime(p.expiry), numeric: true },
    { label: 'Time stop', value: formatTime(p.time_stop), numeric: true },
    { label: 'Created', value: formatDateTime(p.created), numeric: true },
  ];
  const outcome: Fact[] = [
    { label: 'P(target)', value: <span className={pt.calibrated ? '' : 'text-muted'}>{pt.text}</span> },
    { label: 'P(stop)', value: num(o.p_stop, 2), numeric: true },
    { label: 'P(timeout)', value: num(o.p_timeout, 2), numeric: true },
    { label: 'E[R] gross', value: rMultiple(o.exp_r_gross), numeric: true },
    { label: 'E[R] net', value: rMultiple(o.exp_r_net), numeric: true },
    { label: 'E[R] net, low', value: rMultiple(o.exp_r_net_lo), numeric: true },
    { label: 'Horizon', value: formatDuration(o.horizon_min), numeric: true },
    {
      label: 'Method',
      value: `${codeText(o.method)}${o.method === 'monte_carlo' ? ` · ${int(o.n_paths)} paths` : ''}`,
    },
    { label: 'R quantiles', value: o.r_quantiles.map((x) => num(x, 2)).join(' · '), numeric: true },
  ];
  return (
    <Section title="1 · Plan" aside={<StateBadge state={p.status} />} id="trail-plan">
      <Facts items={facts} />
      <div className="flex items-center gap-2">
        <ProbBar prob={o.p_target} width={120} label={`P(target) of plan ${p.id}`} />
      </div>
      <Facts items={outcome} />
      <Facts
        items={calib.map((c) => ({
          label: c.label,
          value: (
            <span title={c.note}>
              {c.value}
              {c.note && <span className="block text-meta text-muted">{c.note}</span>}
            </span>
          ),
        }))}
      />
      {p.invalidation.length > 0 && (
        <p className="m-0 text-meta text-muted">
          Invalidation:{' '}
          {p.invalidation.map((c) => (
            <code key={c} className="mr-1">
              {c}
            </code>
          ))}
        </p>
      )}
      <EvidenceList items={p.evidence} label={`Evidence for plan ${p.id}`} />
    </Section>
  );
}

function SizeSection({ t, policy }: { t: PlanTrailResponse; policy: Policy | undefined }) {
  const a = t.allocation;
  if (!a)
    return (
      <Section title="2 · Why this size" id="trail-size">
        <p className="m-0 text-muted">{missingStepText('allocation', t.plan.status)}</p>
      </Section>
    );
  const rows = sizingRows(a);
  const notes = sizingNotes(a, t.plan, policy);
  return (
    <Section
      title="2 · Why this size"
      id="trail-size"
      aside={
        <Badge tone={a.qty > 0 ? 'accent' : 'danger'}>
          {a.qty > 0 ? `${int(a.qty)} sh · ${BOUND_LABEL[a.binding]}` : 'NOT FUNDED'}
        </Badge>
      }
    >
      <Facts
        cols={2}
        items={[
          { label: 'Quantity', value: int(a.qty), numeric: true },
          { label: 'Notional', value: money(a.notional), numeric: true },
          { label: 'Risk', value: money(a.risk), numeric: true },
          { label: 'E', value: price(entryPrice(t.plan)), numeric: true },
          { label: 'Rank', value: int(a.rank), numeric: true },
          { label: 'Utility', value: rMultiple(a.utility), numeric: true },
        ]}
      />
      <table className="as-table table-fixed" data-testid="sizing-bounds">
        <caption className="sr-only">Sizing bounds of plan {t.plan.id}</caption>
        <thead>
          <tr>
            <th scope="col">Bound</th>
            <th scope="col" className="w-20 text-right">
              Shares
            </th>
            <th scope="col" className="w-28">
              <span className="sr-only">Binding</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {rows.flatMap((r) => [
            <tr key={r.id} data-bound={r.id} data-binding={r.binding} aria-selected={r.binding || undefined}>
              <th scope="row" className="static border-b-0 bg-transparent font-normal">
                <span className={r.binding ? 'font-semibold text-text' : 'text-text'}>{r.label}</span>
              </th>
              <td className="num border-b-0">{r.value}</td>
              <td className="max-w-none border-b-0">
                {r.binding ? (
                  <Badge tone="accent">
                    <span aria-hidden="true">★</span> BINDING
                  </Badge>
                ) : r.smallest && a.binding !== 'kelly' ? (
                  <span className="text-meta text-muted">smallest</span>
                ) : null}
              </td>
            </tr>,
            <tr key={`${r.id}-formula`} aria-selected={r.binding || undefined}>
              <td colSpan={3} className="h-auto max-w-none whitespace-normal pb-1 text-meta text-muted">
                {r.formula}
              </td>
            </tr>,
          ])}
        </tbody>
      </table>
      {notes.map((n) => (
        <Note key={n.text} tone={n.tone}>
          {n.text}
        </Note>
      ))}
    </Section>
  );
}

function DecisionSection({ t }: { t: PlanTrailResponse }) {
  const d = t.decision;
  if (!d)
    return (
      <Section title="3 · Why approved or rejected" id="trail-decision">
        <p className="m-0 text-muted">{missingStepText('decision', t.plan.status)}</p>
      </Section>
    );
  const failed = d.checks.filter((c) => !c.passed);
  return (
    <Section
      title="3 · Why approved or rejected"
      id="trail-decision"
      aside={<StateBadge state={d.approved ? 'approved' : 'rejected'} />}
    >
      <p className="m-0 text-meta text-muted">
        Decision #{d.id} at {formatTime(d.as_of, { seconds: true })} · policy v{d.policy_version}
      </p>
      {failed.length > 0 && (
        <ul className="m-0 flex list-none flex-col gap-1 rounded-1 border border-danger bg-danger-bg p-2">
          {failed.map((c) => (
            <li key={c.code} className="text-row">
              <span className="font-semibold text-danger">
                <span aria-hidden="true">✕ </span>
                {checkLabel(c.code)}
              </span>{' '}
              <span className="text-text">— {RISK_CODE_MEANING[c.code]}</span>
            </li>
          ))}
        </ul>
      )}
      <CheckList checks={d.checks} label={`Risk checks of plan ${t.plan.id}`} explain />
    </Section>
  );
}

function OrdersSection({ t, sym }: { t: PlanTrailResponse; sym: SymbolInfo | undefined }) {
  const loc = useLocation();
  const orders = trailOrders(t);
  return (
    <Section
      title="4 · Orders"
      id="trail-orders"
      aside={
        orders.length > 0 ? (
          <Link className="text-meta" to={hrefWithRun('/orders', { plan: String(t.plan.id) }, loc.search)}>
            Open in Orders
          </Link>
        ) : undefined
      }
    >
      {orders.length === 0 ? (
        <p className="m-0 text-muted">{missingStepText('orders', t.plan.status)}</p>
      ) : (
        <table className="as-table table-fixed">
          <caption className="sr-only">Orders of plan {t.plan.id}</caption>
          <thead>
            <tr>
              <th scope="col" className="w-10">
                #
              </th>
              <th scope="col">Role</th>
              <th scope="col" className="w-[38%]">
                Type
              </th>
              <th scope="col" className="w-20 text-right">
                Filled
              </th>
              <th scope="col" className="w-28">
                Status
              </th>
            </tr>
          </thead>
          <tbody>
            {orders.map((o) => (
              <tr key={o.id}>
                <td className="tabular">{o.id}</td>
                <td className="max-w-none" title={relationText(o, t.orders)}>
                  {codeText(o.intent.role)}
                  <span className="block text-meta text-muted">{relationText(o, t.orders)}</span>
                </td>
                <td className="max-w-none tabular">
                  {o.intent.side} {orderKindText(o.intent.kind, sym?.tick)}
                </td>
                <td className="num">
                  {int(o.filled_qty)}/{int(o.intent.qty)}
                </td>
                <td className="max-w-none">
                  <StateBadge state={o.status} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Section>
  );
}

function FillsSection({ t, sym }: { t: PlanTrailResponse; sym: SymbolInfo | undefined }) {
  const roleOf = new Map(t.orders.map((o) => [o.id, o.intent.role]));
  return (
    <Section title="5 · Fills" id="trail-fills">
      {t.fills.length === 0 ? (
        <p className="m-0 text-muted">{missingStepText('fills', t.plan.status)}</p>
      ) : (
        <table className="as-table table-fixed">
          <caption className="sr-only">Fills of plan {t.plan.id}</caption>
          <thead>
            <tr>
              <th scope="col" className="w-14">
                Time
              </th>
              <th scope="col">Order</th>
              <th scope="col" className="w-28 text-right">
                Qty @ price
              </th>
              <th scope="col" className="w-16 text-right">
                Ref
              </th>
              <th scope="col" className="w-20 text-right">
                Slip
              </th>
            </tr>
          </thead>
          <tbody>
            {t.fills.map((f) => (
              <tr key={f.id}>
                <td className="tabular">{formatTime(f.ts, { suffix: false })}</td>
                <td>
                  #{f.order} {codeText(roleOf.get(f.order) ?? '')}
                </td>
                <td className="num">
                  {int(f.qty)} @ {price(f.px, sym?.tick)}
                </td>
                <td className="num text-muted">{price(f.ref_px, sym?.tick)}</td>
                <td className="num">{`${moneySigned(f.slippage_bps, 1)} bps`}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Section>
  );
}

function TradeSection({ t, sym }: { t: PlanTrailResponse; sym: SymbolInfo | undefined }) {
  const tr = t.trade;
  if (!tr)
    return (
      <Section title="6 · Trade" id="trail-trade">
        <p className="m-0 text-muted">{missingStepText('trade', t.plan.status)}</p>
      </Section>
    );
  const tick = sym?.tick;
  return (
    <Section
      title="6 · Trade"
      id="trail-trade"
      aside={
        <Badge tone={tr.net > 0 ? 'ok' : tr.net < 0 ? 'danger' : 'neutral'}>
          <span aria-hidden="true">{tr.net > 0 ? '▲' : tr.net < 0 ? '▼' : '▪'}</span> {rMultiple(tr.r)}
        </Badge>
      }
    >
      <Facts
        cols={2}
        items={[
          { label: 'Exit reason', value: codeText(tr.exit_reason) },
          { label: 'Hit target', value: tr.hit_target ? 'yes' : 'no' },
          { label: 'Entry', value: `${price(tr.entry_px, tick)} ${formatTime(tr.entry_ts)}`, numeric: true },
          { label: 'Exit', value: `${price(tr.exit_px, tick)} ${formatTime(tr.exit_ts)}`, numeric: true },
          { label: 'Quantity', value: int(tr.qty), numeric: true },
          { label: 'Held', value: formatDuration(tr.hold_min), numeric: true },
          { label: 'Gross', value: moneySigned(tr.gross, 2), numeric: true },
          { label: 'Fees', value: money(tr.fees, 2), numeric: true },
          { label: 'Net', value: moneySigned(tr.net, 2), numeric: true },
          { label: 'R', value: rMultiple(tr.r), numeric: true },
          { label: 'MAE', value: rMultiple(-Math.abs(tr.mae_r)), numeric: true },
          { label: 'MFE', value: rMultiple(tr.mfe_r), numeric: true },
          { label: 'Slip entry', value: `${moneySigned(tr.slip_entry_bps, 1)} bps`, numeric: true },
          { label: 'Slip exit', value: `${moneySigned(tr.slip_exit_bps, 1)} bps`, numeric: true },
          { label: 'Stated P', value: tr.p_target === null ? '—' : num(tr.p_target, 2), numeric: true },
          { label: 'Regime', value: tr.regime },
        ]}
      />
    </Section>
  );
}

/** docs/10 §6: every proposed plan is also resolved in the shadow, entered or not, so the evaluation is not biased. */
function ResolutionSection({ t, title = '7 · Shadow resolution' }: { t: PlanTrailResponse; title?: string }) {
  const r = t.resolution;
  return (
    <Section title={title} id="trail-resolution">
      {r ? (
        <Facts
          cols={2}
          items={[
            { label: 'Outcome', value: codeText(r.outcome) },
            { label: 'Resolved', value: formatTime(r.resolved), numeric: true },
            { label: 'Entered', value: r.entered ? formatTime(r.entered) : 'no', numeric: true },
            { label: 'R', value: rMultiple(r.r), numeric: true },
            { label: 'MAE', value: rMultiple(-Math.abs(r.mae_r)), numeric: true },
            { label: 'MFE', value: rMultiple(r.mfe_r), numeric: true },
          ]}
        />
      ) : (
        <p className="m-0 text-muted">
          Not resolved yet: the plan is resolved in the shadow when its time stop passes.
        </p>
      )}
      <p className="m-0 mt-1 text-meta text-muted">
        What the plan would have done as proposed, whether or not it was funded; used for calibration.
      </p>
    </Section>
  );
}

export const TrailPanel = forwardRef<
  HTMLHeadingElement,
  {
    planId: number | null;
    trail: PlanTrailResponse | undefined;
    loading: boolean;
    error: unknown;
    onRetry: () => void;
    symbols: Map<number, SymbolInfo>;
    policy: Policy | undefined;
  }
>(function TrailPanel({ planId, trail, loading, error, onRetry, symbols, policy }, headingRef) {
  const loc = useLocation();
  if (planId === null)
    return (
      <div className="p-3">
        <Empty title="Select a plan to see its trail.">
          Use <kbd>j</kbd>/<kbd>k</kbd> or the arrow keys in the table; the trail answers why this size and why approved
          or rejected.
        </Empty>
      </div>
    );
  if (error)
    return (
      <div className="p-3">
        <ErrorBox error={error} onRetry={onRetry} title={`Could not load the trail of plan ${planId}.`} />
      </div>
    );
  if (loading || !trail)
    return (
      <div className="p-3" aria-busy="true">
        <h2 ref={headingRef} tabIndex={-1} className="m-0 mb-2 text-section font-semibold">
          Plan {planId}
        </h2>
        <Skeleton rows={12} />
      </div>
    );
  const sym = symbols.get(trail.plan.symbol);
  const ticker = trail.plan.ticker;
  const shadow = isShadow(trail.plan);
  return (
    <div data-testid="plan-trail">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border px-3 py-2">
        <h2 ref={headingRef} tabIndex={-1} className="m-0 text-section font-semibold outline-none">
          {shadow ? 'Shadow plan' : 'Plan'} {trail.plan.id} · <span className="mono">{ticker}</span>
        </h2>
        <Link className="text-meta" to={hrefWithRun(`/symbol/${ticker}`, {}, loc.search)}>
          Symbol
        </Link>
      </div>
      {shadow ? (
        <>
          <div className="flex flex-col gap-1 px-3 pt-3" data-testid="shadow-note">
            <p className="m-0">
              <StateBadge state={trail.plan.status} />{' '}
              <span className="text-meta">
                Shadow because{' '}
                <strong>{trail.plan.shadow_reason ? codeText(trail.plan.shadow_reason) : 'not stated'}</strong>
                {trail.plan.shadow_reason ? `: ${ABSTAIN_MEANING[trail.plan.shadow_reason]}` : ''}
              </span>
            </p>
            <p className="m-0 text-meta text-muted">
              A shadow plan is followed for calibration only: it is never sized, never goes to the risk gate and never
              places an order, so it has no size or gate sections.
              {trail.plan.status === 'superseded'
                ? ' Superseded: a newer shadow plan for the same setup replaced it.'
                : ''}
            </p>
          </div>
          <PlanSection t={trail} sym={sym} />
          <ResolutionSection t={trail} title="2 · Shadow resolution" />
        </>
      ) : (
        <>
          <div className="px-3 pt-3">
            <PlanTrail trail={trail} />
          </div>
          <PlanSection t={trail} sym={sym} />
          <SizeSection t={trail} policy={policy} />
          <DecisionSection t={trail} />
          <OrdersSection t={trail} sym={sym} />
          <FillsSection t={trail} sym={sym} />
          <TradeSection t={trail} sym={sym} />
          <ResolutionSection t={trail} />
        </>
      )}
    </div>
  );
});
