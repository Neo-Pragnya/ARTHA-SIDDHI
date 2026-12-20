import { mkdirSync } from 'node:fs';
import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';

/** WP-20 Symbol (docs/12 §6.2) against `dev:fixtures`. Screenshots go to the workbench report folder. */
const SHOTS = process.env.AS_SCREENSHOTS_WP20 ?? '../../../reports/wp-20';
const T = 'ZBBC';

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

async function openSymbol(page: Page, query = '', ticker = T) {
  await page.goto(`/symbol/${ticker}${query}`);
  await expect(page.getByRole('heading', { level: 1, name: `Symbol ${ticker}` })).toBeVisible();
}

const details = (page: Page, ticker = T) => page.getByRole('tablist', { name: `${ticker} details` });

test.beforeEach(async ({ page }) => {
  await page.request.post('/api/v1/__fixture/reset');
});

test('typical: header, chart with legend, three panes and the grouped feature set', async ({ page }) => {
  await openSymbol(page);
  await expect(page.getByTestId('symbol-chart')).toBeVisible();
  const legend = page.getByLabel('Chart legend');
  await expect(legend).toContainText('VWAP');
  await expect(legend).toContainText('EMA 9');
  await expect(page.getByText('RSI (14)').first()).toBeVisible();
  await expect(page.getByText('Realised-variance pace').first()).toBeVisible();
  // The probability pane carries its calibration status.
  await expect(page.getByText(/(calibrated|shrunk|uncalibrated) n=\d+ · top day type now/)).toBeVisible();
  // Features: grouped as in docs/06, intraday and daily.
  await expect(page.getByRole('table', { name: 'Intraday features' })).toBeVisible();
  await expect(page.getByRole('table', { name: /Daily features/ })).toBeVisible();
  expect(await page.getByTestId(/^feature-group-/).count()).toBeGreaterThanOrEqual(10);
  await expect(page.getByRole('link', { name: 'Open on Desk' })).toHaveAttribute('href', new RegExp(`sel=${T}`));
});

test('keyboard: [ and ] change the timeframe on the focused chart; arrow keys move between tabs', async ({ page }) => {
  await openSymbol(page);
  const chart = page.getByRole('region', { name: new RegExp(`^${T} chart, 1m\\.`) });
  await chart.focus();
  await page.keyboard.press(']');
  await expect(page).toHaveURL(/[?&]tf=5m/);
  await expect(page.getByTestId('tf-5m')).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press(']');
  await expect(page).toHaveURL(/[?&]tf=15m/);
  await page.keyboard.press('[');
  await expect(page).toHaveURL(/[?&]tf=5m/);
  // Timeframe survives a reload.
  await page.reload();
  await expect(page.getByTestId('tf-5m')).toHaveAttribute('aria-pressed', 'true');
  // Tabs.
  await details(page)
    .getByRole('tab', { name: /Features/ })
    .focus();
  await page.keyboard.press('ArrowRight');
  await expect(page).toHaveURL(/[?&]tab=plans/);
  await expect(page.getByRole('table', { name: `Plans for ${T}` })).toBeVisible();
  await page.keyboard.press('End');
  await expect(page).toHaveURL(/[?&]tab=truth/);
});

test('plans tab: selecting a plan draws its levels on the chart', async ({ page }) => {
  await openSymbol(page, '?tab=plans');
  const rows = page.getByRole('table', { name: `Plans for ${T}` }).locator('tbody tr');
  expect(await rows.count()).toBeGreaterThan(0);
  await expect(page.getByTestId('plan-level')).toHaveCount(0);
  await rows.first().click();
  await expect(page).toHaveURL(/[?&]plan=\d+/);
  await expect(page.getByTestId('plan-level').first()).toBeVisible();
  await expect(page.getByText(/Levels of plan #\d+ are drawn/)).toBeVisible();
  // Keyboard: j moves to the next plan.
  if ((await rows.count()) > 1) {
    await page.keyboard.press('j');
    await expect(rows.nth(1)).toHaveAttribute('aria-selected', 'true');
  }
});

test('trades and catalysts tabs', async ({ page }) => {
  await openSymbol(page, '?tab=trades');
  await expect(
    page.getByRole('table', { name: `Closed trades in ${T}` }).or(page.getByText(`No closed trades in ${T} yet.`)),
  ).toBeVisible();
  await openSymbol(page, '?tab=catalysts', 'ZBAD');
  const cat = page.getByRole('table', { name: 'Catalysts for ZBAD' });
  await expect(cat).toBeVisible();
  expect(await cat.locator('tbody tr').count()).toBeGreaterThan(0);
});

test('truth: hidden until revealed, then inference at the time beside what the generator did', async ({ page }) => {
  await openSymbol(page, '?tab=truth');
  const hidden = page.getByTestId('truth-hidden');
  await expect(hidden).toBeVisible();
  await expect(page.getByTestId('truth-generator')).toHaveCount(0);
  await page.getByTestId('truth-reveal').click();
  const dialog = page.getByRole('dialog', { name: 'Reveal the hidden labels early?' });
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText('truth_revealed');
  // Cancelling keeps the labels hidden.
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(hidden).toBeVisible();
  await page.getByTestId('truth-reveal').click();
  await page.getByTestId('truth-reveal-confirm').click();
  await expect(page.getByText('What inference said at the time')).toBeVisible();
  await expect(page.getByText('What the generator did')).toBeVisible();
  await expect(page.getByTestId('truth-inference')).toBeVisible();
  await expect(page.getByTestId('truth-generator')).toBeVisible();
  await expect(page.getByText(/REVEALED EARLY/)).toBeVisible();
});

test('truth: a past day is shown without a reveal', async ({ page }) => {
  await openSymbol(page, '?tab=truth&day=2025-01-13');
  await expect(page.getByTestId('truth-hidden')).toHaveCount(0);
  await expect(page.getByTestId('truth-generator')).toBeVisible();
  await expect(page.getByText('No inference snapshots stored for this day.')).toBeVisible();
});

test('unknown symbol says so', async ({ page }) => {
  await openSymbol(page, '', 'NOPE');
  await expect(page.getByText('There is no symbol NOPE in this run.')).toBeVisible();
});

test('empty fixture: empty lists say what is missing', async ({ page }) => {
  await openSymbol(page, '?fixture=empty&tab=plans');
  await expect(page.getByText(`No plans for ${T} in this run.`)).toBeVisible();
  await openSymbol(page, '?fixture=empty&tab=catalysts');
  await expect(page.getByText(`No catalyst items for ${T}.`)).toBeVisible();
  await openSymbol(page, '?fixture=empty&tab=trades');
  await expect(page.getByText(`No closed trades in ${T} yet.`)).toBeVisible();
});

test('error fixture: inline error with retry', async ({ page }) => {
  await openSymbol(page, '?fixture=error');
  await expect(page.getByText('Could not load the symbol.')).toBeVisible();
  await expect(page.getByText('Could not load the features.')).toBeVisible();
  await expect(page.getByRole('button', { name: /Retry/ }).first()).toBeVisible();
});

for (const theme of ['dark', 'light'] as const) {
  test(`no serious or critical axe violations (${theme})`, async ({ page }) => {
    await page.addInitScript((t) => localStorage.setItem('as.theme', t), theme);
    for (const q of ['', '?tab=plans&plan=14', '?tab=truth', '?tab=truth&day=2025-01-13', '?fixture=error']) {
      await openSymbol(page, q);
      await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
      await page.waitForTimeout(300);
      expect(await seriousViolations(page), `${theme} ${q}`).toEqual([]);
    }
    await openSymbol(page, '?tab=truth');
    await page.getByTestId('truth-reveal').click();
    expect(await seriousViolations(page), `${theme} reveal dialog`).toEqual([]);
    await page.getByTestId('truth-reveal-confirm').click();
    await expect(page.getByTestId('truth-generator')).toBeVisible();
    expect(await seriousViolations(page), `${theme} revealed`).toEqual([]);
  });
}

for (const width of [1280, 1920]) {
  test(`no sideways scroll at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    for (const q of ['', '?tab=plans', '?tab=trades', '?tab=catalysts&x=1']) {
      await openSymbol(page, q);
      await page.waitForTimeout(200);
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
      );
      expect(overflow, q).toBeLessThanOrEqual(0);
    }
  });
}

test('screenshots for review', async ({ page }) => {
  mkdirSync(SHOTS, { recursive: true });
  for (const theme of ['dark', 'light'] as const) {
    await page.request.post('/api/v1/__fixture/reset');
    await page.addInitScript((t) => localStorage.setItem('as.theme', t), theme);
    await openSymbol(page);
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
    await page.waitForTimeout(600);
    await page.screenshot({ path: `${SHOTS}/symbol-${theme}.png` });
    await page.getByRole('table', { name: 'Intraday features' }).scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SHOTS}/symbol-features-${theme}.png` });
    await openSymbol(page, '?tab=plans&plan=14');
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${SHOTS}/symbol-plan-${theme}.png` });
    await openSymbol(page, '?tab=truth');
    await page.getByTestId('truth-hidden').scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SHOTS}/symbol-truth-hidden-${theme}.png` });
    await page.getByTestId('truth-reveal').click();
    await page.getByTestId('truth-reveal-confirm').click();
    await page.getByTestId('truth-generator').scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SHOTS}/symbol-truth-${theme}.png` });
  }
  await openSymbol(page, '?fixture=error');
  await page.screenshot({ path: `${SHOTS}/symbol-error-light.png` });
});
