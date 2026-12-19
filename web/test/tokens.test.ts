import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

/**
 * docs/12 §3.1: tokens.css and tokens.json hold the same values, and every documented colour pair passes WCAG
 * contrast in both themes — 4.5:1 for text, 3:1 for controls, focus ring and chart marks.
 */
const dir = join(import.meta.dirname, '../src/tokens');
const css = readFileSync(join(dir, 'tokens.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
type Group = { min: number; foreground: string[]; on: string[]; pairs: [string, string][] };
const json = JSON.parse(readFileSync(join(dir, 'tokens.json'), 'utf8')) as {
  scale: Record<string, string>;
  color: Record<'dark' | 'light', Record<string, string>>;
  contrast: Record<string, Group>;
};

function block(selector: string): Record<string, string> {
  const at = css.indexOf(selector);
  if (at < 0) throw new Error(`no block ${selector}`);
  const open = css.indexOf('{', at);
  const body = css.slice(open + 1, css.indexOf('}', open));
  const out: Record<string, string> = {};
  for (const m of body.matchAll(/--as-([\w-]+):\s*([^;]+);/g)) out[m[1]!] = m[2]!.trim();
  return out;
}

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5]
    .map((i) => Number.parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

const pairs = Object.entries(json.contrast).flatMap(([group, g]) => [
  ...g.foreground.flatMap((fg) => g.on.map((bg) => ({ group, min: g.min, fg, bg }))),
  ...g.pairs.map(([fg, bg]) => ({ group, min: g.min, fg, bg })),
]);

describe('design tokens', () => {
  it('tokens.css and tokens.json are equal', () => {
    expect(block(':root {')).toEqual(json.scale);
    expect(block(':root,')).toEqual(json.color.dark);
    expect(block(':root[data-theme="light"] {')).toEqual(json.color.light);
  });

  it('both themes define the same colour tokens, all as #rrggbb', () => {
    expect(Object.keys(json.color.light).sort()).toEqual(Object.keys(json.color.dark).sort());
    for (const theme of [json.color.dark, json.color.light])
      for (const v of Object.values(theme)) expect(v).toMatch(/^#[0-9a-f]{6}$/i);
  });

  it('defines every group of docs/12 §3.1', () => {
    const names = Object.keys(json.color.dark);
    for (const n of ['bg', 'surface', 'surface-2', 'inset', 'border', 'control-border', 'text', 'muted', 'faint'])
      expect(names).toContain(n);
    for (const n of ['accent', 'accent-bg', 'focus', 'ok', 'ok-bg', 'warn', 'warn-bg', 'danger', 'danger-bg'])
      expect(names).toContain(n);
    for (const n of ['up', 'down', 'flat', 'p-0', 'p-1', 'p-2', 'p-3', 'p-4']) expect(names).toContain(n);
    for (let i = 1; i <= 8; i++) expect(names).toContain(`bucket-${i}`);
    expect(Object.keys(json.scale)).toEqual(
      expect.arrayContaining(['row-h', 'control-h', 'touch-coarse', 'dur', 'ease']),
    );
    expect(css).toMatch(/prefers-reduced-motion: reduce[\s\S]*--as-dur: 0ms/);
    expect(css).toMatch(/:focus-visible\s*{[^}]*outline:/);
  });

  it('documents only real tokens, with the WCAG minimums', () => {
    expect(json.contrast.text?.min).toBe(4.5);
    expect(json.contrast.ui?.min).toBe(3);
    for (const p of pairs) {
      expect(json.color.dark, p.fg).toHaveProperty(p.fg);
      expect(json.color.dark, p.bg).toHaveProperty(p.bg);
    }
    expect(pairs.length).toBeGreaterThan(60);
  });

  it('the probability ramp is sequential (monotonic luminance) in both themes', () => {
    const ramp = (t: 'dark' | 'light') => [0, 1, 2, 3, 4].map((i) => luminance(json.color[t][`p-${i}`]!));
    const d = ramp('dark');
    const l = ramp('light');
    for (let i = 1; i < 5; i++) {
      expect(d[i]!).toBeGreaterThan(d[i - 1]!);
      expect(l[i]!).toBeLessThan(l[i - 1]!);
    }
  });

  for (const theme of ['dark', 'light'] as const)
    it(`every documented pair passes in the ${theme} theme`, () => {
      const c = json.color[theme];
      const failures = pairs
        .map((p) => ({ ...p, ratio: contrast(c[p.fg]!, c[p.bg]!) }))
        .filter((p) => p.ratio < p.min)
        .map((p) => `${p.fg} on ${p.bg}: ${p.ratio.toFixed(2)} < ${p.min}`);
      expect(failures).toEqual([]);
    });
});
