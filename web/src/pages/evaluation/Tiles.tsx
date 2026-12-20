/** Headline tiles (docs/12 §6.6): each value with its sample size; a ratio below 30 trades reads "n too small". */
import type { EvalSummary } from '../../lib/types.ts';
import { Skeleton } from '../../ui/kit.tsx';
import { headlineTiles, type Tile } from './model.ts';

function TileView({ t }: { t: Tile }) {
  const valueClass =
    t.state === 'small'
      ? 'text-section text-warn'
      : t.state === 'missing'
        ? 'text-section text-faint'
        : t.tone === 'up'
          ? 'text-up'
          : t.tone === 'down'
            ? 'text-down'
            : 'text-text';
  return (
    <div
      className="flex min-w-0 flex-col gap-0.5 rounded-2 border border-border bg-surface px-3 py-2"
      data-testid={`tile-${t.id}`}
      data-state={t.state}
    >
      <dt className="truncate text-meta font-medium text-muted">{t.label}</dt>
      <dd className="m-0 flex min-w-0 flex-col gap-0.5">
        <span className={`truncate font-semibold tabular text-title ${valueClass}`} title={t.why ?? undefined}>
          {t.state === 'small' && <span aria-hidden="true">⚠ </span>}
          {t.value}
          {t.why && <span className="sr-only"> ({t.why})</span>}
        </span>
        <span className="text-meta text-muted tabular line-clamp-2" title={t.detail}>
          {t.detail}
        </span>
      </dd>
    </div>
  );
}

export function HeadlineTiles({ summary, loading }: { summary: EvalSummary | undefined; loading?: boolean }) {
  if (!summary) {
    return (
      <div className="grid grid-cols-2 gap-2 md:grid-cols-4 2xl:grid-cols-8" aria-busy={loading || undefined}>
        {Array.from({ length: 8 }, (_, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: placeholder tiles
          <Skeleton key={i} className="h-16" />
        ))}
      </div>
    );
  }
  return (
    <dl className="m-0 grid grid-cols-2 gap-2 md:grid-cols-4 2xl:grid-cols-8" aria-label="Headline results">
      {headlineTiles(summary).map((t) => (
        <TileView key={t.id} t={t} />
      ))}
    </dl>
  );
}
