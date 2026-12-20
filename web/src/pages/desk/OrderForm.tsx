/**
 * Manual paper order (docs/12 §6.1, docs/04 §7): side, quantity, type, prices and a protective stop. The order goes
 * through the risk gate; the form shows the command acknowledgement, then the gate's decision (every check) when it
 * arrives on the `decisions` channel.
 */
import { type FormEvent, useMemo, useRef, useState } from 'react';
import { appliesAfter } from '../../lib/adapt/commands.ts';
import { errorText } from '../../lib/api.ts';
import { codeText, price } from '../../lib/format.ts';
import { formatTime } from '../../lib/time.ts';
import type { Ts } from '../../lib/types.ts';
import { CheckList } from '../../ui/evidence/CheckList.tsx';
import { Button, ErrorBox, Field, focusFirstInvalid, StateBadge } from '../../ui/kit.tsx';
import { useClock } from '../../ui/shell/queries.ts';
import { announce } from '../../ui/store.ts';
import {
  buildOrder,
  EMPTY_ORDER,
  type OrderForm as Form,
  matchDecision,
  ORDER_TYPES,
  type OrderErrors,
} from './model.ts';
import { useDecisions, usePlaceOrder } from './queries.ts';

interface Sent {
  summary: string;
  /** Null when neither the acknowledgement nor the clock gave a time (matching then relies on `seen`). */
  appliesAfter: Ts | null;
  seen: Set<number>;
}

export function OrderForm({
  ticker,
  symbolId,
  last,
  readOnly,
}: {
  ticker: string;
  symbolId: number | null | undefined;
  last: number | null;
  readOnly: boolean;
}) {
  const [form, setForm] = useState<Form>(EMPTY_ORDER);
  const [errors, setErrors] = useState<OrderErrors>({});
  const [sent, setSent] = useState<Sent | null>(null);
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLFormElement>(null);
  const place = usePlaceOrder();
  const { clock } = useClock();
  const decisions = useDecisions();
  const decision = useMemo(
    () => (sent ? matchDecision(decisions.data, symbolId, sent.appliesAfter, sent.seen) : null),
    [decisions.data, symbolId, sent],
  );
  const set = <K extends keyof Form>(k: K, v: Form[K]) => setForm((f) => ({ ...f, [k]: v }));
  const needPx = form.type === 'limit' || form.type === 'stop_limit';
  const needTrigger = form.type === 'stop' || form.type === 'stop_limit';

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (readOnly) return;
    const { body, errors: errs } = buildOrder(ticker, form, last);
    setErrors(errs);
    if (!body) {
      requestAnimationFrame(() => focusFirstInvalid(ref.current));
      return;
    }
    const seen = new Set(
      (decisions.data ?? [])
        .filter((d) => d.subject.type === 'manual' && d.subject.symbol === symbolId)
        .map((d) => d.id),
    );
    const k = body.kind;
    const summary = `${body.side.toUpperCase()} ${body.qty} ${ticker} ${codeText(k.type)}${
      k.type === 'limit'
        ? ` ${price(k.px)}`
        : k.type === 'stop'
          ? ` ${price(k.px)}`
          : k.type === 'stop_limit'
            ? ` ${price(k.stop)} / ${price(k.limit)}`
            : ''
    }${body.stop_px ? `, stop ${price(body.stop_px)}` : ', no stop'}`;
    place.mutate(body, {
      onSuccess: (ack) => {
        setSent({ summary, appliesAfter: appliesAfter(ack, clock?.now), seen });
        announce(`Paper order sent to the gate: ${summary}`);
      },
      onError: (err) => announce(`Order not sent: ${errorText(err)}`),
    });
  };

  return (
    <details open={open} onToggle={(e) => setOpen((e.target as HTMLDetailsElement).open)} data-testid="order-form">
      <summary className="cursor-pointer px-3 py-1.5 text-row font-semibold hover:bg-surface-2">
        Manual paper order · {ticker}
      </summary>
      <form
        ref={ref}
        onSubmit={submit}
        noValidate
        className="flex flex-col gap-2 px-3 pb-3"
        aria-label={`Paper order for ${ticker}`}
      >
        {readOnly && <p className="m-0 text-meta text-muted">Stored runs are read-only.</p>}
        <div className="grid grid-cols-3 gap-2">
          <Field label="Side">
            <select value={form.side} onChange={(e) => set('side', e.target.value as Form['side'])} disabled={readOnly}>
              <option value="buy">Buy</option>
              <option value="sell">Sell</option>
            </select>
          </Field>
          <Field label="Quantity" error={errors.qty ?? null}>
            <input
              inputMode="numeric"
              value={form.qty}
              onChange={(e) => set('qty', e.target.value)}
              disabled={readOnly}
              className="w-full"
            />
          </Field>
          <Field label="Type">
            <select value={form.type} onChange={(e) => set('type', e.target.value as Form['type'])} disabled={readOnly}>
              {ORDER_TYPES.map((t) => (
                <option key={t} value={t}>
                  {codeText(t)}
                </option>
              ))}
            </select>
          </Field>
          {needTrigger && (
            <Field label="Trigger" error={errors.trigger ?? null}>
              <input
                inputMode="decimal"
                value={form.trigger}
                onChange={(e) => set('trigger', e.target.value)}
                disabled={readOnly}
                className="w-full"
              />
            </Field>
          )}
          {needPx && (
            <Field label="Limit" error={errors.px ?? null}>
              <input
                inputMode="decimal"
                value={form.px}
                onChange={(e) => set('px', e.target.value)}
                disabled={readOnly}
                className="w-full"
              />
            </Field>
          )}
          <Field label="Stop" error={errors.stopPx ?? null}>
            <input
              inputMode="decimal"
              value={form.stopPx}
              onChange={(e) => set('stopPx', e.target.value)}
              disabled={readOnly}
              className="w-full"
              placeholder="protective"
            />
          </Field>
        </div>
        <div className="flex items-center justify-between gap-2">
          <span className="text-meta text-muted">Last {price(last)} · goes through the risk gate</span>
          <Button type="submit" variant="primary" busy={place.isPending} busyLabel="Sending…" disabled={readOnly}>
            Send paper order
          </Button>
        </div>
        {place.error && <ErrorBox error={place.error} title="The order was not accepted." />}
        {sent && (
          <section
            aria-label="Gate decision"
            className="flex flex-col gap-1 rounded-1 border border-border p-2"
            data-testid="gate-decision"
          >
            <p className="m-0 text-meta">
              <span className="text-muted">Sent:</span> {sent.summary}
              {sent.appliesAfter ? ` · applies after ${formatTime(sent.appliesAfter, { seconds: true })}` : ''}
            </p>
            {decision ? (
              <>
                <div className="flex items-center gap-2">
                  <StateBadge state={decision.approved ? 'approved' : 'rejected'} />
                  <span className="text-meta text-muted">
                    Decision {decision.id} · {formatTime(decision.as_of)} · policy v{decision.policy_version}
                  </span>
                </div>
                <CheckList checks={decision.checks} label={`Gate checks for the manual order in ${ticker}`} />
              </>
            ) : decisions.error ? (
              <ErrorBox
                error={decisions.error}
                onRetry={() => void decisions.refetch()}
                title="Could not load decisions."
              />
            ) : (
              <p className="m-0 text-meta text-muted" aria-busy="true">
                Waiting for the gate's decision (applied at the next kernel step)…
              </p>
            )}
          </section>
        )}
      </form>
    </details>
  );
}
