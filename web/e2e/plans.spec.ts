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

const plansTable = (page: Page) => page.getByRole('table', { name: 'Plans', exact: true });
const trail = (page: Page) => page.getByTestId('plan-trail');

test.beforeEach(async ({ page }) => {
  await page.request.post('/api/v1/__fixture/reset');
});

test('typical: the pipeline table, status filter and counts', async ({ page }) => {
  await page.goto('/plans');
  await expect(page.getByRole('heading', { level: 1, name: 'Plans' })).toBeVisible();
  const rows = plansTable(page).locator('tbody tr');
  // Wait for the first page: while it loads the table shows eight placeholder rows.
  await expect(plansTable(page).locator('tbody tr:not([data-placeholder])').first()).toBeVisible();
  const total = await rows.count();
  expect(total).toBeGreaterThan(5);
  const filters = page.getByRole('group', { name: 'Filter plans by status' });
  await expect(filters.getByRole('button', { name: /^All/ })).toHaveAttribute('aria-pressed', 'true');
  await filters.getByRole('button', { name: /^Rejected/ }).click();
  await expect(page).toHaveURL(/status=rejected/);
  await expect.poll(() => rows.count()).toBeLessThan(total);
  const rejected = await rows.count();
  expect(rejected).toBeGreaterThan(0);
  for (const t of await plansTable(page).locator('tbody tr td:last-child').allTextContents())
    expect(t).toContain('REJECTED');
  // The filter survives a reload (state in the URL).
  await page.reload();
  await expect(filters.getByRole('button', { name: /^Rejected/ })).toHaveAttribute('aria-pressed', 'true');
  await expect(rows).toHaveCount(rejected);
});

test('keyboard: j moves the selection, Enter moves focus to the trail', async ({ page }) => {
  await page.goto('/plans');
  const first = plansTable(page).locator('tbody tr:not([data-placeholder])').first();
  await expect(first).toBeVisible();
  await first.focus();
  await page.keyboard.press('j');
  await expect(page).toHaveURL(/plan=\d+/);
  const selected = plansTable(page).locator('tbody tr[aria-selected="true"]');
  await expect(selected).toHaveCount(1);
  await expect(selected).toBeFocused();
  await page.keyboard.press('j');
  await page.keyboard.press('k');
  await expect(trail(page)).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 2, name: /^Plan \d+ ·/ })).toBeFocused();
  await expect(page.locator('output')).toContainText(/Selected plan \d+/);
});

test('trail of a closed plan: why this size, why approved, orders, fills and trade', async ({ page }) => {
  await page.goto('/plans?plan=1');
  const t = trail(page);
  await expect(t.getByRole('heading', { level: 2, name: /^Plan 1 ·/ })).toBeVisible();
  // Every bound, exactly the binding one marked.
  const bounds = t.getByTestId('sizing-bounds');
  await expect(bounds.locator('tr[data-bound]')).toHaveCount(6);
  await expect(bounds.locator('tr[data-binding="true"]')).toHaveCount(1);
  await expect(bounds.getByText(/★\s*BINDING/)).toBeVisible();
  // Every check with its value against the limit and its meaning.
  const checks = t.getByRole('table', { name: 'Risk checks of plan 1' });
  await expect(checks.locator('tr[data-check]')).toHaveCount(27);
  await expect(t.getByText('All 27 checks passed.', { exact: true })).toBeVisible();
  await expect(checks.locator('tr[data-meaning="insufficient_cash"]')).toContainText('available cash');
  await expect(t.getByRole('table', { name: 'Orders of plan 1' }).locator('tbody tr')).toHaveCount(3);
  await expect(t.getByRole('table', { name: 'Fills of plan 1' }).locator('tbody tr')).toHaveCount(2);
  await expect(t.getByText(/Exit reason/)).toBeVisible();
  // Link to the plan's orders.
  await t.getByRole('link', { name: 'Open in Orders' }).click();
  await expect(page).toHaveURL(/\/orders\?plan=1/);
});

test('trail of a rejected plan lists the failed check first with its meaning', async ({ page }) => {
  await page.goto('/plans?plan=3');
  const t = trail(page);
  await expect(t.getByRole('heading', { level: 2, name: /^Plan 3 ·/ })).toBeVisible();
  const checks = t.getByRole('table', { name: 'Risk checks of plan 3' });
  const firstCheck = checks.locator('tr[data-check]').first();
  await expect(firstCheck).toHaveAttribute('data-passed', 'false');
  await expect(firstCheck).toContainText('FAIL');
  await expect(t.getByText(/checks failed/).first()).toBeVisible();
  await expect(t.getByText('No orders: the risk gate rejected the plan.')).toBeVisible();
});

test('abstentions tab answers why nothing was proposed', async ({ page }) => {
  await page.goto('/plans');
  await page.getByRole('tab', { name: /Abstentions/ }).click();
  await expect(page).toHaveURL(/tab=abstentions/);
  await expect(page.getByTestId('abstention-headline')).toContainText(/abstentions? against \d+ plans?/);
  const table = page.getByRole('table', { name: 'Abstentions' });
  await expect(table.locator('tbody tr:not([data-placeholder])').first()).toBeVisible();
  const codes = page.getByRole('group', { name: 'Filter abstentions by code' });
  const second = codes.getByRole('button').nth(1);
  const code = await second.getAttribute('data-filter');
  await second.click();
  await expect(page).toHaveURL(new RegExp(`code=${code}`));
  await table.locator('tbody tr:not([data-placeholder])').first().click();
  await expect(page.getByRole('list', { name: 'Abstention evidence' })).toBeVisible();
});

test('shadow plans: Real by default, Shadow and All in the URL, marked rows, no size or gate sections', async ({
  page,
}) => {
  await page.goto('/plans');
  const views = page.getByRole('group', { name: 'Real or shadow plans' });
  await expect(views.getByRole('button', { name: /^Real/ })).toHaveAttribute('aria-pressed', 'true');
  await expect(plansTable(page).locator('tbody tr.as-row-shadow')).toHaveCount(0);
  await views.getByRole('button', { name: /^Shadow/ }).click();
  await expect(page).toHaveURL(/shadow=shadow/);
  const shadowRows = plansTable(page).locator('tbody tr');
  await expect(shadowRows.first()).toBeVisible();
  await expect(plansTable(page).locator('tbody tr:not(.as-row-shadow)')).toHaveCount(0);
  await expect(shadowRows.first().getByTestId('shadow-status')).toBeVisible();
  await shadowRows.first().click();
  const t = trail(page);
  await expect(t.getByRole('heading', { level: 2, name: /^Shadow plan \d+ ·/ })).toBeVisible();
  await expect(t.getByTestId('shadow-note')).toContainText('never sized');
  await expect(t.getByRole('heading', { name: /Shadow resolution/ })).toBeVisible();
  await expect(t.getByRole('heading', { name: /Size|Why approved or rejected/ })).toHaveCount(0);
  await views.getByRole('button', { name: /^All/ }).click();
  await expect(page).toHaveURL(/shadow=all/);
  await page.reload();
  await expect(views.getByRole('button', { name: /^All/ })).toHaveAttribute('aria-pressed', 'true');
});

test('an abstention links to its shadow plan', async ({ page }) => {
  await page.goto('/plans?tab=abstentions');
  const link = page.getByTestId('abstention-plan-link').first();
  await expect(link).toBeVisible();
  await link.click();
  await expect(page).toHaveURL(/shadow=all/);
  await expect(page).toHaveURL(/plan=\d+/);
  await expect(trail(page).getByTestId('shadow-note')).toBeVisible();
});

test('empty fixture: says what is missing', async ({ page }) => {
  await page.goto('/plans?fixture=empty');
  await expect(page.getByText(/^No plans for /)).toBeVisible();
  await page.getByRole('tab', { name: /Abstentions/ }).click();
  await expect(page.getByText('No abstentions recorded today.')).toBeVisible();
});

test('error fixture: inline error with retry and request id', async ({ page }) => {
  await page.goto('/plans?fixture=error');
  const err = page.getByRole('alert').filter({ hasText: 'Could not load this.' }).first();
  await expect(err).toBeVisible();
  await expect(err).toContainText(/Request req_/);
  await expect(err.getByRole('button', { name: 'Retry' })).toBeVisible();
});

for (const theme of ['dark', 'light'] as const) {
  test(`no serious or critical axe violations (${theme})`, async ({ page }) => {
    await setTheme(page, theme);
    for (const path of ['/plans?plan=1', '/plans?plan=3', '/plans?tab=abstentions', '/plans?fixture=empty']) {
      await page.goto(path);
      await expect(page.getByRole('heading', { level: 1, name: 'Plans' })).toBeVisible();
      await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
      await page.waitForTimeout(300);
      expect(await seriousViolations(page), path).toEqual([]);
    }
  });
}

for (const width of [1280, 1920]) {
  test(`no sideways scroll at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    for (const path of ['/plans?plan=1', '/plans?tab=abstentions']) {
      await page.goto(path);
      await expect(page.getByRole('heading', { level: 1, name: 'Plans' })).toBeVisible();
      await page.waitForTimeout(300);
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
      );
      expect(overflow, `${path} at ${width}`).toBeLessThanOrEqual(0);
    }
  });
}

test('screenshots for review', async ({ page }) => {
  mkdirSync(SHOTS, { recursive: true });
  for (const theme of ['dark', 'light'] as const) {
    await page.addInitScript((t) => localStorage.setItem('as.theme', t), theme);
    await page.goto('/plans?plan=3');
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
    await expect(trail(page)).toBeVisible();
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${SHOTS}/plans-${theme}.png` });
    await page.getByRole('heading', { name: '3 · Why approved or rejected' }).scrollIntoViewIfNeeded();
    await page.waitForTimeout(200);
    await page.screenshot({ path: `${SHOTS}/plans-trail-${theme}.png` });
    await page.goto('/plans?tab=abstentions');
    await expect(page.getByTestId('abstention-headline')).toBeVisible();
    await page.waitForTimeout(300);
    await page.screenshot({ path: `${SHOTS}/plans-abstentions-${theme}.png` });
  }
});
