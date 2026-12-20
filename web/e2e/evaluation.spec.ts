import { expect, test } from '@playwright/test';
import { noSidewaysScroll, reset, seriousViolations, setTheme, shoot } from './wp22-helpers.ts';

const DENSE = '/evaluation?run=run_p4c8e2a7b1d3';

test.beforeEach(async ({ page }) => {
  await reset(page);
});

test('typical: ratios below 30 trades read "n too small" with the sample size', async ({ page }) => {
  await page.goto('/evaluation');
  await expect(page.getByRole('heading', { level: 1, name: 'Evaluation' })).toBeVisible();
  const win = page.getByTestId('tile-win');
  await expect(win).toHaveAttribute('data-state', 'small');
  await expect(win).toContainText('n too small');
  await expect(win).toContainText(/n=\d+ trades · needs 30/);
  for (const id of ['exp', 'pf', 'sharpe', 'psr'])
    await expect(page.getByTestId(`tile-${id}`)).toHaveAttribute('data-state', 'small');
  await expect(page.getByTestId('tile-trades')).toHaveAttribute('data-state', 'ok');
  // Calibration: counts, intervals and the adjacent bin table.
  await expect(page.getByTestId('calibration-n')).toContainText('n=212 resolved plans');
  const bins = page.getByRole('table', { name: /Reliability of stated P\(target\): bins/ });
  await expect(bins.getByRole('columnheader', { name: 'Interval' })).toBeVisible();
  await expect(bins.getByRole('row')).toHaveCount(11);
  await expect(page.getByRole('table', { name: 'Closed trades' })).toBeVisible();
});

test('dense stored run: ratios shown with n, attribution by keyboard', async ({ page }) => {
  await page.goto(DENSE);
  const win = page.getByTestId('tile-win');
  await expect(win).toHaveAttribute('data-state', 'ok');
  await expect(win).toContainText('of 236 trades');
  await expect(page.getByTestId('tile-exp')).toContainText(/5–95% .* · n=236 trades/);
  await expect(page.getByTestId('attribution-total')).toContainText('n=236');
  // Tabs: arrow keys move the grouping, and it lands in the URL.
  await page.getByRole('tab', { name: 'Strategy' }).focus();
  await page.keyboard.press('ArrowRight');
  await expect(page).toHaveURL(/by=bucket/);
  await expect(page.getByRole('tab', { name: 'Bucket' })).toBeFocused();
  await expect(page.getByRole('table', { name: 'Attribution' })).toContainText('late morning');
  // Trades: j/k selection is kept in the URL.
  const first = page.getByRole('table', { name: 'Closed trades' }).locator('tbody tr:not([data-placeholder])').first();
  await first.focus();
  await page.keyboard.press('j');
  await expect(page).toHaveURL(/trade=\d+/);
  await page.keyboard.press('j');
  await expect(
    page.getByRole('table', { name: 'Closed trades' }).locator('tbody tr[aria-selected="true"]'),
  ).toHaveCount(1);
});

test('empty, error and no-run fixtures', async ({ page }) => {
  await page.goto('/evaluation?fixture=empty');
  await expect(page.getByText('No resolved plans yet.')).toBeVisible();
  await expect(page.getByText('No closed trades to attribute yet.')).toBeVisible();
  await expect(page.getByTestId('tile-trades')).toContainText('0');
  await page.goto('/evaluation?fixture=error');
  await expect(page.getByRole('alert').filter({ hasText: 'Could not load the results.' })).toContainText(
    /Request req_/,
  );
  await expect(page.getByRole('button', { name: 'Retry' }).first()).toBeVisible();
  await page.goto('/evaluation?fixture=norun');
  await expect(page.getByText('No active run — start one in Lab.')).toBeVisible();
  await page.getByRole('link', { name: 'Open Lab' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Lab' })).toBeVisible();
});

for (const theme of ['dark', 'light'] as const) {
  test(`axe has no serious or critical violations (${theme})`, async ({ page }) => {
    await setTheme(page, theme);
    for (const path of ['/evaluation', DENSE, '/evaluation?fixture=empty', '/evaluation?fixture=error']) {
      await page.goto(path);
      await expect(page.getByRole('heading', { level: 1, name: 'Evaluation' })).toBeVisible();
      await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
      await page.waitForTimeout(300);
      expect(await seriousViolations(page), path).toEqual([]);
    }
  });
}

for (const width of [1280, 1920]) {
  test(`no sideways scroll at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    for (const path of ['/evaluation', DENSE]) {
      await page.goto(path);
      await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
      await noSidewaysScroll(page, `${path} at ${width}`);
    }
  });
}

test('screenshots for review', async ({ page }) => {
  for (const theme of ['dark', 'light'] as const) {
    await page.addInitScript((t) => localStorage.setItem('as.theme', t), theme);
    await page.goto(DENSE);
    await expect(page.getByTestId('tile-win')).toHaveAttribute('data-state', 'ok');
    await shoot(page, `evaluation-${theme}`);
    await page.goto('/evaluation');
    await expect(page.getByTestId('tile-win')).toHaveAttribute('data-state', 'small');
    await shoot(page, `evaluation-small-n-${theme}`);
  }
});
