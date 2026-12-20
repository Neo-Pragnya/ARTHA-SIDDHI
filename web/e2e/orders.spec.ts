import { mkdirSync } from 'node:fs';
import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';

const SHOTS = process.env.AS_SCREENSHOTS ?? '../../../reports/wp-21';

async function setTheme(page: Page, theme: 'dark' | 'light') {
  await page.addInitScript((t) => localStorage.setItem('as.theme', t), theme);
}

async function seriousViolations(page: Page) {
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

const blotter = (page: Page) => page.getByRole('table', { name: 'Orders', exact: true });
const panel = (page: Page) => page.getByTestId('order-panel');

test.beforeEach(async ({ page }) => {
  await page.request.post('/api/v1/__fixture/reset');
});

test('typical: the blotter and its status filter', async ({ page }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading', { level: 1, name: 'Orders' })).toBeVisible();
  const rows = blotter(page).locator('tbody tr');
  await expect(rows.first()).toBeVisible();
  const total = await rows.count();
  const filters = page.getByRole('group', { name: 'Filter orders by status' });
  await filters.getByRole('button', { name: /^Working/ }).click();
  await expect(page).toHaveURL(/status=working/);
  await expect.poll(() => rows.count()).toBeLessThan(total);
  expect(await rows.count()).toBeGreaterThan(0);
  for (const t of await rows.allTextContents()) expect(t).toMatch(/NEW|HELD|PARTIALLY FILLED/);
});

test('an entry shows its fills with slippage and its bracket children; children link back', async ({ page }) => {
  await page.goto('/orders?order=1');
  const p = panel(page);
  await expect(p.getByRole('heading', { level: 2, name: /^Order 1 ·/ })).toBeVisible();
  const fills = p.getByRole('table', { name: 'Fills of order 1' });
  await expect(fills.locator('tbody tr')).toHaveCount(1);
  await expect(fills.locator('tbody tr:not([data-placeholder])').first()).toContainText(/[+−]?\d+\.\d/);
  await expect(p.getByText(/Reference price for this .* order: mid at decision time/)).toBeVisible();
  await expect(p.getByText(/^Children — the bracket/)).toBeVisible();
  const child = p.getByRole('button', { name: /^Select order \d+$/ }).first();
  const childName = (await child.getAttribute('aria-label')) ?? '';
  const childId = childName.replace(/\D/g, '');
  await child.click();
  await expect(page).toHaveURL(new RegExp(`order=${childId}`));
  await expect(p.getByRole('heading', { level: 2, name: new RegExp(`^Order ${childId} ·`) })).toBeVisible();
  await expect(p.getByText(/^Parent — /)).toBeVisible();
  await expect(p.getByText(/One-cancels-other group/)).toBeVisible();
});

test('keyboard: j selects, Enter moves to the detail, working orders can be cancelled', async ({ page }) => {
  await page.goto('/orders?status=working');
  const first = blotter(page).locator('tbody tr:not([data-placeholder])').first();
  await expect(first).toBeVisible();
  await first.focus();
  await page.keyboard.press('j');
  await expect(page).toHaveURL(/order=\d+/);
  await expect(panel(page)).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 2, name: /^Order \d+ ·/ })).toBeFocused();
  const cancel = panel(page).getByRole('button', { name: 'Cancel order' });
  await expect(cancel).toBeVisible();
  await cancel.focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('output')).toContainText(/Cancel requested for order \d+/);
});

test('a plan filter from the plan trail', async ({ page }) => {
  await page.goto('/orders?plan=1');
  await expect(page.getByText(/Orders of/)).toBeVisible();
  const plans = await blotter(page).locator('tbody tr td:nth-child(10)').allTextContents();
  expect(plans.length).toBeGreaterThan(0);
  for (const t of plans) expect(t.trim()).toBe('1');
  await page.getByRole('button', { name: 'Show all orders' }).click();
  await expect(page).not.toHaveURL(/plan=/);
});

test('a stored run is read-only: no cancelling', async ({ page }) => {
  await page.goto('/orders?run=run_7k2m4q8x1c9d&status=working');
  await blotter(page).locator('tbody tr:not([data-placeholder])').first().click();
  await expect(panel(page).getByRole('button', { name: 'Cancel order' })).toBeDisabled();
});

test('empty fixture: says what is missing', async ({ page }) => {
  await page.goto('/orders?fixture=empty');
  await expect(page.getByText('No orders yet.')).toBeVisible();
});

test('error fixture: inline error with retry and request id', async ({ page }) => {
  await page.goto('/orders?fixture=error');
  const err = page.getByRole('alert').filter({ hasText: 'Could not load this.' }).first();
  await expect(err).toBeVisible();
  await expect(err).toContainText(/Request req_/);
  await expect(err.getByRole('button', { name: 'Retry' })).toBeVisible();
});

for (const theme of ['dark', 'light'] as const) {
  test(`no serious or critical axe violations (${theme})`, async ({ page }) => {
    await setTheme(page, theme);
    for (const path of ['/orders?order=1', '/orders?order=3', '/orders?fixture=empty']) {
      await page.goto(path);
      await expect(page.getByRole('heading', { level: 1, name: 'Orders' })).toBeVisible();
      await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
      await page.waitForTimeout(300);
      expect(await seriousViolations(page), path).toEqual([]);
    }
  });
}

for (const width of [1280, 1920]) {
  test(`no sideways scroll at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await page.goto('/orders?order=1');
    await expect(panel(page)).toBeVisible();
    await page.waitForTimeout(300);
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    expect(overflow).toBeLessThanOrEqual(0);
  });
}

test('screenshots for review', async ({ page }) => {
  mkdirSync(SHOTS, { recursive: true });
  for (const theme of ['dark', 'light'] as const) {
    await page.addInitScript((t) => localStorage.setItem('as.theme', t), theme);
    await page.goto('/orders?order=3');
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
    await expect(panel(page)).toBeVisible();
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${SHOTS}/orders-${theme}.png` });
  }
});
