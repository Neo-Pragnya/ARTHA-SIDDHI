/**
 * The notice that results carry (docs/11 §6): the synthetic-market sentence with a SYNTHETIC badge and, for an
 * exercise run, the exercise sentence with an EXERCISE badge. The text is the server's (`/meta` or the report's
 * `notice`); `lib/notice.ts` splits it.
 */
import type { ReactNode } from 'react';
import { splitNotice } from '../lib/notice.ts';
import { Badge } from './kit.tsx';

export function ResultNotice({
  notice,
  extra,
  truthRevealed = false,
}: {
  notice: string;
  extra?: ReactNode;
  /** The run's `truth_revealed` mark: hidden labels were shown before the clock passed their day. */
  truthRevealed?: boolean;
}) {
  const { synthetic, exercise } = splitNotice(notice);
  return (
    <div
      className="flex flex-col gap-1 rounded-2 border border-warn bg-warn-bg px-3 py-2 text-row text-text"
      data-testid="synthetic-notice"
    >
      <p className="m-0 flex flex-wrap items-center gap-2">
        <Badge tone="warn">SYNTHETIC</Badge>
        <span>{synthetic}</span>
        {extra}
      </p>
      {truthRevealed && (
        <p className="m-0 flex flex-wrap items-center gap-2" data-testid="truth-revealed-notice">
          <Badge tone="warn">TRUTH REVEALED</Badge>
          <span>
            Hidden labels of this run were revealed before the clock passed their day; these results were watched with
            knowledge the inference did not have.
          </span>
        </p>
      )}
      {exercise && (
        <p className="m-0 flex flex-wrap items-center gap-2" data-testid="exercise-notice">
          <Badge tone="danger">EXERCISE</Badge>
          <span>{exercise}</span>
        </p>
      )}
    </div>
  );
}
