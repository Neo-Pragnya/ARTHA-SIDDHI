import { mkdirSync } from 'node:fs';
import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';

/** WP-20 Desk (docs/12 §6.1) against `dev:fixtures`. Screenshots go to the workbench report folder. */
const SHOTS = process.env.AS_SCREENSHOTS_WP20 ?? '../../../reports/wp-20';

async function reset(page: Page) {
  await page.request.post('/api/v1/__fixture/reset');
}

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

const screener = (page: Page, tab = 'candidates') => page.getByRole('table', { name: `Screener ${tab}` });

async function openDesk(page: Page, path = '/') {
  await page.goto(path);
  await expect(page.getByRole('heading', { level: 1, name: 'Desk' })).toBeVisible();
}

test.beforeEach(async ({ page }) => {
  await reset(page);
});

test('typical: screener, chart and inspector for the top candidate', async ({ page }) => {
  await openDesk(page);
  const table = screener(page);
  await expect(table).toBeVisible();
  await expect(page.getByTestId('scan-as-of')).toHaveText(/^Scan \d\d:\d\d ET · \d+ symbols$/);
  const rows = table.locator('tbody tr');
  expect(await rows.count()).toBeGreaterThan(5);
  // Rank 1 is selected by default and drives the chart and the inspector.
  const first = rows.first();
  await expect(first).toHaveAttribute('aria-selected', 'true');
  const ticker = (await first.locator('td').nth(1).locator('.mono').textContent())?.trim() ?? '';
  await expect(page.getByRole('region', { name: `Chart of ${ticker}` })).toBeVisible();
  await expect(page.getByTestId('symbol-chart')).toBeVisible();
  await expect(page.getByRole('complementary', { name: `Inspector for ${ticker}` })).toBeVisible();
  for (const s of ['regime', 'patterns', 'volatility', 'plans', 'evidence'])
    await expect(page.getByTestId(`inspector-${s}`)).toBeVisible();
  // Probabilities carry their calibration status.
  await expect(page.getByTestId('inspector-patterns')).toContainText(/(calibrated|shrunk) n=\d+|uncalibrated/);
  await expect(page.getByRole('list', { name: 'Regime probabilities' }).getByRole('listitem')).toHaveCount(4);
  // Chart legend: VWAP, EMAs, opening range, markers.
  const legend = page.getByLabel('Chart legend');
  await expect(legend).toContainText('VWAP');
  await expect(legend).toContainText('EMA 9');
  await expect(legend).toContainText('Opening range');
  await expect(legend).toContainText(/Markers\s*\d+ plans · \d+ fills/);
});

test('keyboard: j/k move the selection, Enter opens the symbol, / focuses the filter', async ({ page }) => {
  await openDesk(page);
  const rows = screener(page).locator('tbody tr');
  await rows.first().click();
  await page.keyboard.press('j');
  await expect(rows.nth(1)).toHaveAttribute('aria-selected', 'true');
  await expect(rows.nth(1)).toBeFocused();
  const second = (await rows.nth(1).locator('td').nth(1).locator('.mono').textContent())?.trim() ?? '';
  await expect(page).toHaveURL(new RegExp(`[?&]sel=${second}`));
  await page.keyboard.press('ArrowDown');
  await expect(rows.nth(2)).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('k');
  await expect(rows.nth(1)).toHaveAttribute('aria-selected', 'true');
  // A pushed scan may re-rank between key presses, so read the ticker of the row now selected.
  const back = (await rows.nth(1).locator('td').nth(1).locator('.mono').textContent())?.trim() ?? '';
  await expect(page.locator('output')).toContainText(`Selected ${back}`);
  await expect(page).toHaveURL(new RegExp(`[?&]sel=${back}`));
  // Selection survives a reload (it is in the URL).
  await page.reload();
  await expect(screener(page).locator('tbody tr[aria-selected="true"]')).toContainText(back);
  // "/" focuses the screener filter; typing filters by ticker and lands in the URL.
  await page.locator('main').click({ position: { x: 5, y: 5 } });
  await page.keyboard.press('/');
  const box = page.getByRole('searchbox', { name: /Filter by ticker/ });
  await expect(box).toBeFocused();
  await box.fill(back);
  await expect(page).toHaveURL(new RegExp(`[?&]q=${back}`));
  await expect(screener(page).locator('tbody tr')).toHaveCount(1);
  await page.keyboard.press('Escape');
  await expect(page).not.toHaveURL(/[?&]q=/);
  // Enter opens the symbol page.
  await screener(page).locator('tbody tr[aria-selected="true"]').focus();
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(new RegExp(`/symbol/${back}$`));
  await expect(page.getByRole('heading', { level: 1, name: `Symbol ${back}` })).toBeVisible();
});

test('inspector: resized by keyboard and pointer, kept over a reload, reset by Home', async ({ page }) => {
  await page.addInitScript(() => {
    if (!sessionStorage.getItem('as.e2e.kept')) localStorage.removeItem('as.inspectorWidth');
  });
  await openDesk(page);
  const edge = page.getByTestId('inspector-resize');
  const pane = page.locator('aside').filter({ has: edge });
  const width = async () => Math.round((await pane.boundingBox())?.width ?? 0);
  const start = await width();
  expect(start).toBeGreaterThan(300);
  await edge.focus();
  await page.keyboard.press('Shift+ArrowLeft');
  await expect.poll(width).toBe(start + 64);
  await expect(edge).toHaveAttribute('aria-valuenow', String(start + 64));
  const box = await edge.boundingBox();
  if (!box) throw new Error('resize edge not laid out');
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 40, box.y + box.height / 2, { steps: 4 });
  await page.mouse.up();
  await expect.poll(width).toBe(start + 24);
  await page.evaluate(() => sessionStorage.setItem('as.e2e.kept', '1'));
  await page.reload();
  await expect.poll(width).toBe(start + 24);
  await page.getByTestId('inspector-resize').focus();
  await page.keyboard.press('Home');
  await expect.poll(width).toBe(start);
  for (let i = 0; i < 40; i++) await page.keyboard.press('Shift+ArrowLeft');
  await expect.poll(width).toBe(720);
});

test('tabs, tag filter and the paused sort hint', async ({ page }) => {
  await openDesk(page);
  const lists = page.getByRole('tablist', { name: 'Screener lists' });
  await lists.getByRole('tab', { name: /Rejected/ }).click();
  await expect(page).toHaveURL(/[?&]tab=rejected/);
  const rejected = screener(page, 'rejected');
  await expect(rejected).toBeVisible();
  await expect(rejected.getByRole('columnheader', { name: 'Rejected for' })).toBeVisible();
  // Arrow keys move between tabs.
  await lists.getByRole('tab', { name: /Rejected/ }).focus();
  await page.keyboard.press('ArrowRight');
  await expect(page).toHaveURL(/[?&]tab=held/);
  await expect(screener(page, 'held').locator('tbody tr')).not.toHaveCount(0);
  await page.keyboard.press('Home');
  await expect(page).not.toHaveURL(/[?&]tab=/);
  // Tag filter.
  const tag = page.getByRole('group', { name: 'Filter by tag' }).getByRole('button').first();
  await tag.click();
  await expect(tag).toHaveAttribute('aria-pressed', 'true');
  await expect(page).toHaveURL(/[?&]tag=/);
  // The chip count matches the filtered rows (read after the click: a pushed scan may change it).
  await expect(async () => {
    const n = Number(/(\d+)\s*$/.exec((await tag.textContent()) ?? '')?.[1]);
    expect(await screener(page).locator('tbody tr').count()).toBe(n);
  }).toPass();
  await tag.click();
  await expect(page).not.toHaveURL(/[?&]tag=/);
  // Pointing at the live table freezes its order.
  await screener(page).locator('tbody tr').nth(2).hover();
  await expect(page.getByTestId('sort-paused')).toBeVisible();
});

test('plan levels are drawn while a plan is pointed at or selected', async ({ page }) => {
  await openDesk(page);
  const plan = page.getByTestId(/^plan-\d+$/).first();
  await expect(plan).toBeVisible();
  await expect(page.getByTestId('plan-level')).toHaveCount(0);
  await plan.hover();
  await expect(page.getByTestId('plan-level').first()).toBeVisible();
  expect(await page.getByTestId('plan-level').count()).toBeGreaterThanOrEqual(3);
  await expect(page.getByTestId('levels-source')).toContainText('while pointed at');
  await page.mouse.move(5, 5);
  await expect(page.getByTestId('plan-level')).toHaveCount(0);
  // Keyboard: focus shows, Enter selects (URL), evidence follows.
  await plan.focus();
  await expect(page.getByTestId('plan-level').first()).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(plan).toHaveAttribute('aria-pressed', 'true');
  await expect(page).toHaveURL(/[?&]plan=\d+/);
  await expect(page.getByTestId('inspector-evidence')).toContainText(/Plan #\d+/);
  await page.locator('main').click({ position: { x: 5, y: 5 } });
  await expect(page.getByTestId('levels-source')).toContainText('selected in the inspector');
});

test('manual order: validation, then the gate decision arrives', async ({ page }) => {
  await openDesk(page);
  const form = page.getByTestId('order-form');
  await form.locator('summary').click();
  await form.getByRole('button', { name: 'Send paper order' }).click();
  await expect(form.getByLabel('Quantity')).toBeFocused();
  await expect(form).toContainText('Whole number of shares above zero.');
  await form.getByLabel('Quantity').fill('100');
  await form.getByLabel('Limit').fill('20');
  await form.getByLabel('Stop', { exact: true }).fill('19.5');
  await form.getByRole('button', { name: 'Send paper order' }).click();
  const decision = page.getByTestId('gate-decision');
  await expect(decision).toContainText('Sent: BUY 100');
  await expect(decision).toContainText('APPROVED');
  await expect(decision.getByRole('table', { name: /Gate checks/ })).toBeVisible();
  // Without a stop the fixture gate rejects and lists the failed check.
  await form.getByLabel('Stop', { exact: true }).fill('');
  await form.getByLabel('Type').selectOption('market');
  await form.getByRole('button', { name: 'Send paper order' }).click();
  await expect(decision).toContainText('no stop');
  await expect(decision).toContainText('REJECTED');
  await expect(decision).toContainText('FAIL');
});

test('live: a new scan replaces the table', async ({ page }) => {
  await openDesk(page);
  const asOf = page.getByTestId('scan-as-of');
  const before = await asOf.textContent();
  await page.locator('main').click({ position: { x: 5, y: 5 } });
  await page.keyboard.press('Shift+.');
  await expect(asOf).not.toHaveText(before ?? '');
});

test('empty fixture: says there is no scan yet', async ({ page }) => {
  await openDesk(page, '/?fixture=empty');
  await expect(page.getByText('No scan yet.')).toBeVisible();
  await expect(page.getByText(/first scan runs at 09:45 ET/)).toBeVisible();
});

test('error fixture: inline error with request id and retry', async ({ page }) => {
  await openDesk(page, '/?fixture=error');
  const alert = page.getByRole('alert').first();
  await expect(alert).toContainText('Fixture error variant');
  await expect(alert).toContainText(/Request req_/);
  await expect(alert.getByRole('button', { name: 'Retry' })).toBeVisible();
});

for (const theme of ['dark', 'light'] as const) {
  test(`no serious or critical axe violations (${theme})`, async ({ page }) => {
    await setTheme(page, theme);
    await openDesk(page);
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
    await expect(page.getByTestId('symbol-chart')).toBeVisible();
    await page.getByTestId('order-form').locator('summary').click();
    expect(await seriousViolations(page)).toEqual([]);
    for (const path of ['/?tab=rejected', '/?fixture=empty', '/?fixture=error']) {
      await openDesk(page, path);
      await page.waitForTimeout(300);
      expect(await seriousViolations(page), path).toEqual([]);
    }
  });
}

for (const width of [1280, 1920]) {
  test(`no sideways scroll at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await openDesk(page);
    await expect(page.getByTestId('symbol-chart')).toBeVisible();
    await page.waitForTimeout(200);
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
    await openDesk(page);
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
    await expect(page.getByTestId('symbol-chart')).toBeVisible();
    await page.waitForTimeout(600);
    await page.screenshot({ path: `${SHOTS}/desk-${theme}.png` });
    await page
      .getByTestId(/^plan-\d+$/)
      .first()
      .hover();
    await page.waitForTimeout(300);
    await page.screenshot({ path: `${SHOTS}/desk-plan-hover-${theme}.png` });
    const form = page.getByTestId('order-form');
    await form.locator('summary').click();
    await form.getByLabel('Quantity').fill('100');
    await form.getByLabel('Limit').fill('20');
    await form.getByLabel('Stop', { exact: true }).fill('19.5');
    await form.getByRole('button', { name: 'Send paper order' }).click();
    await expect(page.getByTestId('gate-decision')).toContainText('APPROVED');
    await page.getByTestId('gate-decision').scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SHOTS}/desk-order-${theme}.png` });
    await openDesk(page, '/?tab=rejected');
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${SHOTS}/desk-rejected-${theme}.png` });
  }
  await openDesk(page, '/?fixture=empty');
  await page.screenshot({ path: `${SHOTS}/desk-empty-light.png` });
  await openDesk(page, '/?fixture=error');
  await page.screenshot({ path: `${SHOTS}/desk-error-light.png` });
});
