/** Shared steps of the Evaluation, Lab and Settings specs (WP-22). */
import { mkdirSync } from 'node:fs';
import AxeBuilder from '@axe-core/playwright';
import { expect, type Page } from '@playwright/test';

export const SHOTS = process.env.AS_SCREENSHOTS_WP22 ?? '../../../reports/wp-22';

export async function reset(page: Page) {
  await page.request.post('/api/v1/__fixture/reset');
}

export async function setTheme(page: Page, theme: 'dark' | 'light') {
  await page.addInitScript((t) => localStorage.setItem('as.theme', t), theme);
}

/** Serious and critical axe violations, as short strings (empty when clean). */
export async function seriousViolations(page: Page) {
  const r = await new AxeBuilder({ page }).analyze();
  return r.violations
    .filter((v) => v.impact === 'serious' || v.impact === 'critical')
    .map(
      (v) =>
        `${v.id}: ${v.nodes
          .map((n) => n.target.join(' '))
          .slice(0, 3)
          .join(' | ')}`,
    );
}

export async function noSidewaysScroll(page: Page, label: string) {
  await page.waitForTimeout(150);
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow, label).toBeLessThanOrEqual(0);
}

/** A 1440×900 screenshot and a tall one (the whole screen scrolled into one image). */
export async function shoot(page: Page, name: string) {
  mkdirSync(SHOTS, { recursive: true });
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
  const h = await page.evaluate(() => document.querySelector('main')?.scrollHeight ?? 900);
  await page.setViewportSize({ width: 1440, height: Math.min(6000, h + 120) });
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/${name}-full.png` });
  await page.setViewportSize({ width: 1440, height: 900 });
}
