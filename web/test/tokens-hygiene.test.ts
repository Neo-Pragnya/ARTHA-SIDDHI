import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';

/**
 * docs/12 §3.1: components use tokens only. Any raw colour (hex, rgb(), hsl()) or arbitrary pixel class in `src/`
 * outside `src/tokens/` fails this test.
 */
const src = join(import.meta.dirname, '../src');
function files(dir: string): string[] {
  return readdirSync(dir).flatMap((n) => {
    const p = join(dir, n);
    if (statSync(p).isDirectory()) return p.endsWith('tokens') ? [] : files(p);
    return /\.(tsx?|css)$/.test(n) && !n.endsWith('.d.ts') ? [p] : [];
  });
}
const HEX = /(?<![\w&])#[0-9a-fA-F]{3}(?:[0-9a-fA-F]{3})?(?:[0-9a-fA-F]{2})?\b/g;
const FUNC = /\b(?:rgba?|hsla?)\(/g;
const PX_CLASS = /-\[\d+(?:\.\d+)?px\]/g;

describe('token hygiene', () => {
  it('no raw colours or arbitrary pixel classes outside src/tokens', () => {
    const hits: string[] = [];
    for (const f of files(src)) {
      const lines = readFileSync(f, 'utf8').split('\n');
      lines.forEach((line, i) => {
        if (/^\s*(\/\/|\*)/.test(line)) return;
        for (const re of [HEX, FUNC, PX_CLASS])
          for (const m of line.matchAll(re)) hits.push(`${relative(src, f)}:${i + 1}: ${m[0]}`);
      });
    }
    expect(hits).toEqual([]);
  });
});
