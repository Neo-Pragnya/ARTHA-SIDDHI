/**
 * The Desk inspector (docs/12 §6.1): collapsible sections Regime, Patterns, Volatility, Plans, Evidence and Position
 * for the selected symbol. Hovering a plan draws its levels on the chart; selecting a plan or a hypothesis (in the
 * URL) chooses the evidence listed.
 */
import type { ReactNode } from 'react';
import { useSearchParams } from 'react-router';
import { codeText, money, moneySigned, multiple, num, pct, price, rMultiple } from '../../lib/format.ts';
import { formatDuration, formatTime, minutesBetween } from '../../lib/time.ts';
import type {
  FeatureSet,
  InferenceResult,
  MarketRegime,
  PatternHypothesis,
  Position,
  ScreenerRow,
  TradePlan,
} from '../../lib/types.ts';
import { BUCKET_META } from '../../ui/buckets.ts';
import { ProbBar } from '../../ui/charts/svg.tsx';
import { EvidenceList } from '../../ui/evidence/EvidenceList.tsx';
import { ProbCell } from '../../ui/evidence/ProbCell.tsx';
import { Badge, ErrorBox, Missing, Skeleton, StateBadge } from '../../ui/kit.tsx';
import { entryPrice } from '../symbol/chart-model.ts';
import { byProbability, evidenceChoice, inspectorPlans, regimeSlices } from './model.ts';

function Section({ id, title, meta, children }: { id: string; title: string; meta?: ReactNode; children: ReactNode }) {
  return (
    <details open className="group border-b border-border" data-testid={`inspector-${id}`}>
      <summary className="flex cursor-pointer list-none items-center justify-between gap-2 px-3 py-1.5 hover:bg-surface-2">
        <h3 className="m-0 flex items-center gap-1 text-row font-semibold">
          <span aria-hidden="true" className="inline-block text-muted transition-transform group-open:rotate-90">
            ›
          </span>
          {title}
        </h3>
        {meta && <span className="truncate text-meta text-muted">{meta}</span>}
      </summary>
      <div className="px-3 pb-2">{children}</div>
    </details>
  );
}

function RegimeBar({ regime }: { regime: MarketRegime | null }) {
  const slices = regimeSlices(regime);
  if (!regime) return <Missing why="No regime estimate yet" />;
  return (
    <div className="flex flex-col gap-1">
      <svg viewBox="0 0 100 8" preserveAspectRatio="none" width="100%" height={12} aria-hidden="true">
        {slices.map((s, i) => (
          <rect
            key={s.state}
            x={s.from * 100}
            y={0}
            width={s.p * 100}
            height={8}
            className={['fill-p-4', 'fill-p-2', 'fill-p-1', 'fill-p-0'][i]}
            stroke="currentColor"
            strokeWidth={0.2}
          />
        ))}
      </svg>
      <ul className="m-0 grid list-none grid-cols-4 gap-1 p-0 text-meta" aria-label="Regime probabilities">
        {slices.map((s) => (
          <li
            key={s.state}
            className={`flex flex-col ${s.state === regime.state ? 'font-semibold text-text' : 'text-muted'}`}
          >
            <span>
              {s.state === regime.state && <span aria-hidden="true">● </span>}
              {s.label}
            </span>
            <span className="tabular">{num(s.p, 2)}</span>
          </li>
        ))}
      </ul>
      <p className="m-0 text-meta text-muted">
        Filtered model posterior (no calibration status in the contract) ·{' '}
        {regime.warm ? 'warm' : 'not warm — strategies ignore it'} · model v{regime.model_version} ·{' '}
        {formatTime(regime.as_of)}
      </p>
    </div>
  );
}

function Hypotheses({
  title,
  items,
  scope,
  current,
  onPick,
}: {
  title: string;
  items: PatternHypothesis[];
  scope: 'intraday' | 'multiday';
  current: string | null;
  onPick: (id: string) => void;
}) {
  return (
    <div className="flex flex-col gap-0.5">
      <h4 className="m-0 text-meta font-semibold text-muted">{title}</h4>
      <ul className="m-0 flex list-none flex-col p-0">
        {byProbability(items).map((h) => {
          const id = `${scope}:${h.kind}`;
          const on = current === id;
          return (
            <li key={h.kind}>
              <button
                type="button"
                aria-pressed={on}
                onClick={() => onPick(id)}
                className={`grid w-full grid-cols-[6.5rem_minmax(0,1fr)] items-center gap-2 rounded-1 px-1 py-0.5 text-left text-row hover:bg-surface-2 ${on ? 'bg-accent-bg font-semibold' : ''}`}
                title="Show this hypothesis's evidence"
              >
                <span className="truncate">{codeText(h.kind)}</span>
                <ProbBar prob={h.prob} width={64} label={codeText(h.kind)} />
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

export interface InspectorProps {
  ticker: string | null;
  row: ScreenerRow | undefined;
  regime: MarketRegime | null;
  features: FeatureSet | null;
  inference: InferenceResult | null;
  inferenceError: unknown;
  inferenceLoading: boolean;
  plans: TradePlan[] | undefined;
  plansError: unknown;
  position: Position | undefined;
  onHoverPlan: (id: number | null) => void;
  footer: ReactNode;
}

export function Inspector(p: InspectorProps) {
  const [sp, setSp] = useSearchParams();
  const planSel = sp.get('plan');
  const ev = sp.get('ev');
  const set = (k: string, v: string | null) => {
    const next = new URLSearchParams(sp);
    if (v === null) next.delete(k);
    else next.set(k, v);
    setSp(next, { replace: true });
  };
  const plans = inspectorPlans(p.plans ?? []);
  const choice = evidenceChoice(ev, { plans, inference: p.inference, row: p.row, plan: planSel });
  const vol = p.inference?.vol;
  const f = p.features?.intraday;

  if (!p.ticker)
    return (
      <aside aria-label="Inspector" className="flex min-h-0 flex-col border-l border-border bg-surface p-3 text-muted">
        Select a symbol in the screener to inspect it.
      </aside>
    );

  return (
    <aside
      aria-label={`Inspector for ${p.ticker}`}
      className="flex min-h-0 min-w-0 flex-col border-l border-border bg-surface"
    >
      <div className="min-h-0 flex-1 overflow-y-auto">
        <Section id="regime" title="Regime" meta={p.regime ? `${p.regime.state.toUpperCase()}` : undefined}>
          <RegimeBar regime={p.regime} />
        </Section>
        <Section
          id="patterns"
          title="Patterns"
          meta={
            p.inference?.abstain
              ? `abstain: ${codeText(p.inference.abstain)}`
              : p.inference
                ? formatTime(p.inference.as_of)
                : undefined
          }
        >
          {p.inferenceError ? (
            <ErrorBox error={p.inferenceError} title="Could not load inference." />
          ) : p.inferenceLoading ? (
            <Skeleton rows={5} />
          ) : !p.inference ? (
            <Missing why="No inference for this symbol yet" />
          ) : (
            <div className="flex flex-col gap-2">
              <Hypotheses
                title="Day type (intraday)"
                items={p.inference.intraday}
                scope="intraday"
                current={choice?.id ?? null}
                onPick={(id) => set('ev', id)}
              />
              <Hypotheses
                title="Episode (multi-day)"
                items={p.inference.multiday}
                scope="multiday"
                current={choice?.id ?? null}
                onPick={(id) => set('ev', id)}
              />
            </div>
          )}
        </Section>
        <Section id="volatility" title="Volatility" meta={vol ? vol.method.toUpperCase() : undefined}>
          {vol ? (
            <dl className="m-0 grid grid-cols-[minmax(0,1fr)_auto] gap-x-3 text-row">
              <dt className="text-muted">σ day (forecast)</dt>
              <dd className="m-0 num">{pct(vol.sigma_day, 2)}</dd>
              <dt className="text-muted">σ remaining today</dt>
              <dd className="m-0 num">{pct(vol.sigma_rem, 2)}</dd>
              <dt className="text-muted">σ per minute</dt>
              <dd className="m-0 num">{pct(vol.sigma_min, 3)}</dd>
              <dt className="text-muted">EWMA · HAR (ann.)</dt>
              <dd className="m-0 num">
                {pct(vol.ewma)} · {pct(vol.har)}
              </dd>
              <dt className="text-muted">Pace (realised ÷ forecast)</dt>
              <dd className="m-0 num">
                {f?.rv_pace === null || f?.rv_pace === undefined ? (
                  <Missing why="Not computed yet" />
                ) : (
                  multiple(f.rv_pace, 2)
                )}
              </dd>
              <dt className="text-muted">Realised today (ann.)</dt>
              <dd className="m-0 num">
                {f?.rv_intraday == null ? <Missing why="Needs 10 minutes" /> : pct(f.rv_intraday)}
              </dd>
            </dl>
          ) : (
            <Missing why="No volatility forecast yet" />
          )}
        </Section>
        <Section id="plans" title="Plans" meta={p.plans ? `${plans.length} for ${p.ticker}` : undefined}>
          {p.plansError ? (
            <ErrorBox error={p.plansError} title="Could not load plans." />
          ) : !p.plans ? (
            <Skeleton rows={2} />
          ) : plans.length === 0 ? (
            <p className="m-0 text-meta text-muted">No plans for {p.ticker} in this run.</p>
          ) : (
            <ul className="m-0 flex list-none flex-col gap-1 p-0" onPointerLeave={() => p.onHoverPlan(null)}>
              {plans.map((pl) => {
                const on = planSel === String(pl.id);
                return (
                  <li key={pl.id}>
                    <button
                      type="button"
                      aria-pressed={on}
                      onPointerEnter={() => p.onHoverPlan(pl.id)}
                      onFocus={() => p.onHoverPlan(pl.id)}
                      onBlur={() => p.onHoverPlan(null)}
                      onClick={() => {
                        const next = new URLSearchParams(sp);
                        if (on) {
                          next.delete('plan');
                          if (ev === `plan:${pl.id}`) next.delete('ev');
                        } else {
                          next.set('plan', String(pl.id));
                          next.set('ev', `plan:${pl.id}`);
                        }
                        setSp(next, { replace: true });
                      }}
                      className={`flex w-full flex-col gap-0.5 rounded-1 border px-2 py-1 text-left text-row hover:bg-surface-2 ${on ? 'border-accent bg-accent-bg' : 'border-border'}`}
                      data-testid={`plan-${pl.id}`}
                    >
                      <span className="flex items-center justify-between gap-2">
                        <span className="truncate">
                          <span className="mono">#{pl.id}</span>{' '}
                          <span className="mono text-meta">{pl.strategy.id}</span>
                        </span>
                        <StateBadge state={pl.status} />
                      </span>
                      <span className="grid grid-cols-3 gap-1 text-meta tabular">
                        <span>
                          <span className="text-muted">E </span>
                          {price(entryPrice(pl.entry, pl.ref_px))}
                        </span>
                        <span>
                          <span className="text-muted">S </span>
                          {price(pl.stop_px)}
                        </span>
                        <span>
                          <span className="text-muted">T </span>
                          {pl.targets[0] ? price(pl.targets[0].px) : '—'}
                        </span>
                      </span>
                      <span className="flex items-center justify-between gap-2 text-meta">
                        <ProbCell prob={pl.outcome.p_target} label={`Plan ${pl.id} P(target)`} />
                        <span className="tabular" title="Expected net R, conservative (lower end)">
                          E[R] {rMultiple(pl.outcome.exp_r_net_lo)}
                        </span>
                        <span className="text-muted">{BUCKET_META[pl.bucket]?.letter}</span>
                      </span>
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
          <p className="m-0 mt-1 text-meta text-muted">Point at or focus a plan to draw its entry, stop and target.</p>
        </Section>
        <Section id="evidence" title="Evidence" meta={choice?.title}>
          {choice ? (
            <>
              <div className="mb-1 flex flex-wrap gap-1">
                <button
                  type="button"
                  className="as-btn h-6 min-h-0 px-1 text-meta"
                  data-variant="ghost"
                  aria-pressed={choice.id === 'score'}
                  onClick={() => set('ev', 'score')}
                >
                  Score
                </button>
                {p.row?.pump_risk && (
                  <button
                    type="button"
                    className="as-btn h-6 min-h-0 px-1 text-meta"
                    data-variant="ghost"
                    aria-pressed={choice.id === 'pump'}
                    onClick={() => set('ev', 'pump')}
                  >
                    Pump-pattern risk
                  </button>
                )}
              </div>
              <EvidenceList
                items={choice.items}
                label={`Evidence: ${choice.title}`}
                stale={!!p.features?.quality.stale}
              />
            </>
          ) : (
            <p className="m-0 text-meta text-muted">No evidence for this symbol yet.</p>
          )}
        </Section>
        {p.position && (
          <Section id="position" title="Position" meta={`${p.position.qty} sh`}>
            <dl className="m-0 grid grid-cols-[minmax(0,1fr)_auto] gap-x-3 text-row">
              <dt className="text-muted">Quantity · average</dt>
              <dd className="m-0 num">
                {p.position.qty} @ {price(p.position.avg_px)}
              </dd>
              <dt className="text-muted">Last</dt>
              <dd className="m-0 num">{price(p.position.last_px)}</dd>
              <dt className="text-muted">Unrealised</dt>
              <dd
                className={`m-0 num ${p.position.unrealized > 0 ? 'text-up' : p.position.unrealized < 0 ? 'text-down' : ''}`}
              >
                {moneySigned(p.position.unrealized, 2)}
              </dd>
              <dt className="text-muted">Stop</dt>
              <dd className="m-0 num">
                {p.position.stop_px === null ? <Missing why="No stop recorded" /> : price(p.position.stop_px)}
              </dd>
              <dt className="text-muted">MAE · MFE price</dt>
              <dd className="m-0 num">
                {price(p.position.mae_px)} · {price(p.position.mfe_px)}
              </dd>
              <dt className="text-muted">Plan · bucket</dt>
              <dd className="m-0 num">
                {p.position.plan === null ? 'manual' : `#${p.position.plan}`} · {BUCKET_META[p.position.bucket]?.label}
              </dd>
              <dt className="text-muted">Cost · time in trade</dt>
              <dd className="m-0 num">
                {money(p.position.cost)} ·{' '}
                {formatDuration(minutesBetween(p.position.opened, p.inference?.as_of ?? null))}
              </dd>
            </dl>
          </Section>
        )}
        {p.row?.pump_risk && p.row.pump_risk.score >= 40 && (
          <div className="px-3 py-2">
            <Badge tone="warn">
              ! Pump-pattern risk {p.row.pump_risk.score.toFixed(0)} (confidence {num(p.row.pump_risk.confidence, 2)})
            </Badge>
          </div>
        )}
      </div>
      <div className="flex-none border-t border-border">{p.footer}</div>
    </aside>
  );
}
