/** WP-40 second pass: shadow plans, burn-in, the exercise notice, run headlines and the zero-quantity words. */
import { describe, expect, it } from 'vitest';
import { BURN_IN_FIXTURE } from '../fixtures/builders.ts';
import { EXERCISE_NOTICE, isExercise, resultNotice, SYNTHETIC_NOTICE, splitNotice } from '../src/lib/notice.ts';
import { shadowResultText } from '../src/lib/plan.ts';
import type { RunConfig } from '../src/lib/types.ts';
import { burnInText, caseSourcesText } from '../src/pages/evaluation/model.ts';
import { headline } from '../src/pages/lab/model.ts';
import { isShadow, parseShadowView, SHADOW_QUERY } from '../src/pages/plans/model.ts';
import { bandGeom } from '../src/ui/charts/stats-geometry.ts';
import { checkHeadline, ZERO_BOUND_WORDS } from '../src/ui/evidence/model.ts';

describe('shadow plans', () => {
  it('maps the Real / Shadow / All filter to the API and defaults to Real', () => {
    expect(parseShadowView(null)).toBe('real');
    expect(parseShadowView('bogus')).toBe('real');
    expect(parseShadowView('shadow')).toBe('shadow');
    expect(SHADOW_QUERY[parseShadowView('all')]).toBe('include');
    expect(SHADOW_QUERY.real).toBe('exclude');
    expect(SHADOW_QUERY.shadow).toBe('only');
  });
  it('recognises a shadow plan by its reason or status', () => {
    expect(isShadow({ status: 'shadow', shadow_reason: 'costs_exceed_edge' })).toBe(true);
    expect(isShadow({ status: 'superseded', shadow_reason: null })).toBe(true);
    expect(isShadow({ status: 'open', shadow_reason: null })).toBe(false);
  });
  it('words a shadow resolution', () => {
    expect(shadowResultText({ outcome: 'target', r: 1.48 })).toBe('target +1.48 R');
    expect(shadowResultText({ outcome: 'stop', r: -1 })).toBe('stop −1.00 R');
    expect(shadowResultText({ outcome: 'not_entered', r: 0 })).toBe('not entered');
    expect(shadowResultText(null)).toBe('unresolved');
  });
});

describe('zero quantity in words', () => {
  it('names the bound that reached zero', () => {
    expect(checkHeadline({ code: 'zero_quantity', passed: false, value: 0, limit: 0, binding: 'bucket' })).toBe(
      'Zero quantity: bucket envelope used up',
    );
    expect(checkHeadline({ code: 'zero_quantity', passed: false, value: 0, limit: 0, binding: null })).toBe(
      'Zero quantity',
    );
    expect(checkHeadline({ code: 'spread_wide', passed: true, value: 1, limit: 25, binding: null })).toBe(
      'Spread wide',
    );
    for (const w of Object.values(ZERO_BOUND_WORDS)) expect(w.length).toBeGreaterThan(8);
  });
});

describe('notices', () => {
  const cfg = (min_edge_r: number) => ({ strategies: { min_edge_r } }) as unknown as RunConfig;
  it('marks a run with a negative edge floor as an exercise run', () => {
    expect(isExercise(cfg(-1))).toBe(true);
    expect(isExercise(cfg(0.05))).toBe(false);
    expect(isExercise(null)).toBe(false);
  });
  it('builds and splits the two-sentence notice', () => {
    expect(resultNotice(false)).toBe(SYNTHETIC_NOTICE);
    const both = resultNotice(true);
    expect(splitNotice(both)).toEqual({ synthetic: SYNTHETIC_NOTICE, exercise: EXERCISE_NOTICE });
    expect(splitNotice(SYNTHETIC_NOTICE).exercise).toBeNull();
  });
});

describe('burn-in and calibration sources', () => {
  it('states the burn-in summary', () => {
    expect(burnInText(BURN_IN_FIXTURE)).toMatch(/^Burn-in: 5 sessions, 19 resolved cases/);
    expect(burnInText(null)).toMatch(/none recorded/);
  });
  it('splits the scored cases', () => {
    expect(caseSourcesText({ n: 10, from_burn_in: 3, from_shadow: 5 })).toBe(
      'Of 10 scored cases: 3 from burn-in, 5 from shadow plans, 2 from real plans.',
    );
  });
});

describe('run headlines and the equity band', () => {
  it('reads net_pnl and trades from the list item', () => {
    expect(headline({ net_pnl: 213.22, trades: 3, config: { starting_cash: 100_000 } })).toBe('+213.22 (+0.21%) · n=3');
    expect(headline({ net_pnl: null, trades: null, config: { starting_cash: 100_000 } })).toBe('—');
  });
  it('draws the band around the starting cash', () => {
    const g = bandGeom(
      [
        { p05: 0.99, p50: 1, p95: 1.02 },
        { p05: 0.98, p50: 1.01, p95: 1.03 },
      ],
      100,
      50,
      0,
    );
    expect(g.lo).toBe(0.98);
    expect(g.hi).toBe(1.03);
    expect(g.area.split(' ')).toHaveLength(4);
    expect(g.base).toBeCloseTo(50 * (1 - (1 - 0.98) / 0.05), 6);
  });
});
