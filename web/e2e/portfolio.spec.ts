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

const dollars = (s: string | null) => Number((s ?? '').replace(/[^0-9.-]/g, ''));
const positions = (page: Page) => page.getByRole('table', { name: 'Positions', exact: true });
const ledger = (page: Page) => page.getByRole('table', { name: 'Cash ledger', exact: true });

test.beforeEach(async ({ page }) => {
  await page.request.post('/api/v1/__fixture/reset');
});

test('typical: cash split, settle dates, available = settled − reserved', async ({ page }) => {
  await page.goto('/portfolio');
  await expect(page.getByRole('heading', { level: 1, name: 'Portfolio' })).toBeVisible();
  const settled = dollars(await page.getByTestId('cash-settled').textContent());
  const reserved = dollars(await page.getByTestId('cash-reserved').textContent());
  const available = dollars(await page.getByTestId('cash-available').textContent());
  expect(settled).toBeGreaterThan(0);
  expect(Math.abs(settled - reserved - available)).toBeLessThan(0.011);
  const unsettled = dollars(await page.getByTestId('cash-unsettled').textContent());
  if (unsettled > 0) {
    // A sale on Tue 14 Jan settles T+1, on Wed 15 Jan.
    await expect(page.getByTestId('settlements')).toContainText('15 Jan 2025');
  }
  await expect(page.getByTestId('limits').locator('tbody tr:not([data-placeholder])').first()).toBeVisible();
});

test('buckets: the current one marked, disabled ones explained, envelopes do not refill', async ({ page }) => {
  await page.goto('/portfolio');
  const buckets = page.getByTestId('buckets');
  await expect(buckets.locator('tr[data-status="current"]')).toHaveCount(1);
  await expect(buckets.locator('tr[data-status="current"]')).toContainText('NOW');
  const disabled = buckets.locator('tr[data-status="disabled"]');
  if ((await disabled.count()) > 0) await expect(disabled.first()).toContainText('DISABLED');
  await expect(page.getByText(/does not refill/i).first()).toBeVisible();
  await expect(page.getByText(/synthetic market/i).first()).toBeVisible();
});

test('keyboard: close a position through the confirm dialog', async ({ page }) => {
  await page.goto('/portfolio');
  const close = positions(page)
    .getByRole('button', { name: /^Close / })
    .first();
  await expect(close).toBeVisible();
  const label = (await close.getAttribute('aria-label')) ?? '';
  const ticker = label.replace('Close ', '');
  await close.focus();
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog', { name: `Close ${ticker} at market?` });
  await expect(dialog).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(close).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: 'Close at market' }).click();
  await expect(page.locator('output')).toContainText(`Close requested for ${ticker}`);
});

test('ledger kind filter lives in the URL', async ({ page }) => {
  await page.goto('/portfolio');
  await expect(ledger(page).locator('tbody tr:not([data-placeholder])').first()).toBeVisible();
  await page.getByRole('group', { name: 'Filter the ledger by kind' }).getByRole('button', { name: /^buy/i }).click();
  await expect(page).toHaveURL(/kind=buy/);
  await expect
    .poll(async () => (await ledger(page).locator('tbody tr').allTextContents()).every((t) => /buy/i.test(t)))
    .toBe(true);
  await page.reload();
  await expect(page).toHaveURL(/kind=buy/);
});

test('a stored run is read-only: no closing', async ({ page }) => {
  await page.goto('/portfolio?run=run_7k2m4q8x1c9d');
  await expect(
    positions(page)
      .getByRole('button', { name: /^Close / })
      .first(),
  ).toBeDisabled();
});

test('empty fixture: says what is missing', async ({ page }) => {
  await page.goto('/portfolio?fixture=empty');
  await expect(page.getByText('No open positions.')).toBeVisible();
  await expect(page.getByText('The ledger is empty.')).toBeVisible();
});

test('error fixture: inline error with retry and request id', async ({ page }) => {
  await page.goto('/portfolio?fixture=error');
  // The error variant fails the positions and ledger endpoints.
  for (const region of ['Positions', 'Cash ledger']) {
    const err = page.getByRole('region', { name: region }).getByRole('alert');
    await expect(err).toContainText('Could not load this.');
    await expect(err).toContainText(/Request req_/);
    await expect(err.getByRole('button', { name: 'Retry' })).toBeVisible();
  }
});

for (const theme of ['dark', 'light'] as const) {
  test(`no serious or critical axe violations (${theme})`, async ({ page }) => {
    await setTheme(page, theme);
    for (const path of ['/portfolio', '/portfolio?fixture=empty']) {
      await page.goto(path);
      await expect(page.getByRole('heading', { level: 1, name: 'Portfolio' })).toBeVisible();
      await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
      await page.waitForTimeout(400);
      expect(await seriousViolations(page), path).toEqual([]);
    }
  });
}

for (const width of [1280, 1920]) {
  test(`no sideways scroll at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await page.goto('/portfolio');
    await expect(page.getByTestId('buckets')).toBeVisible();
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
    await page.goto('/portfolio');
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
    await expect(page.getByTestId('buckets')).toBeVisible();
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${SHOTS}/portfolio-${theme}.png` });
    await page.getByTestId('buckets').scrollIntoViewIfNeeded();
    await page.waitForTimeout(200);
    await page.screenshot({ path: `${SHOTS}/portfolio-buckets-${theme}.png` });
  }
});
