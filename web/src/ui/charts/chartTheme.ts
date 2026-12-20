/**
 * Colours for canvas charts, read from the design tokens at run time (a canvas cannot use CSS variables).
 */
import { tokenValue } from '../../lib/theme.ts';

export interface ChartColours {
  bg: string;
  surface: string;
  text: string;
  muted: string;
  border: string;
  control: string;
  accent: string;
  up: string;
  down: string;
  flat: string;
  ok: string;
  warn: string;
  danger: string;
  shade: string;
  ramp: [string, string, string, string, string];
}

/** `#rrggbb` plus an alpha 0–1 as `#rrggbbaa` (other inputs are returned unchanged). */
export function withAlpha(hex: string, alpha: number): string {
  if (!/^#[0-9a-f]{6}$/i.test(hex)) return hex;
  const a = Math.round(Math.min(1, Math.max(0, alpha)) * 255)
    .toString(16)
    .padStart(2, '0');
  return `${hex}${a}`;
}

export function chartColours(): ChartColours {
  const t = (n: string) => tokenValue(n);
  return {
    bg: t('surface'),
    surface: t('surface'),
    text: t('text'),
    muted: t('muted'),
    border: t('border'),
    control: t('control-border'),
    accent: t('accent'),
    up: t('up'),
    down: t('down'),
    flat: t('flat'),
    ok: t('ok'),
    warn: t('warn'),
    danger: t('danger'),
    shade: t('surface-2'),
    ramp: [t('p-0'), t('p-1'), t('p-2'), t('p-3'), t('p-4')],
  };
}
