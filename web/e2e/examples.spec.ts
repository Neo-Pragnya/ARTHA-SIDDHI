/**
 * WP-46c against the fixture engine: Lab › Examples (search, case page, Run with met / not met, Step through with
 * the CASE mark), the backtest methods (overrides, sweep, sweep table, paired comparison and its refusal), paging,
 * keyboard paths, axe in both themes and screenshots at 1440 and 1024 in both themes.
 */
import { expect, type Page, test } from '@playwright/test';
import { noSidewaysScroll, reset, seriousViolations, setTheme } from './wp22-helpers.ts';

const SHOTS = process.env.AS_SCREENSHOTS_WP46C ?? '../../../reports/wp-46c';

async function shots(page: Page, name: string) {
  for (const width of [1440, 1024]) {
    await page.setViewportSize({ width, height: 900 });
    await page.waitForTimeout(300);
    await noSidewaysScroll(page, `${name} at ${width}`);
    const theme = await page.evaluate(() => document.documentElement.dataset.theme ?? 'dark');
    // The screen scrolls inside <main>: grow the viewport to the whole screen for one image.
    const h = await page.evaluate(() => document.querySelector('main')?.scrollHeight ?? 900);
    await page.setViewportSize({ width, height: Math.min(6000, Math.max(900, h + 200)) });
    await page.waitForTimeout(300);
    await page.screenshot({ path: `${SHOTS}/${name}-${width}-${theme}.png` });
  }
  await page.setViewportSize({ width: 1440, height: 900 });
}

test.beforeEach(async ({ page }) => {
  await reset(page);
});

test('examples: search, open a case, its setup and expectations', async ({ page }) => {
  await page.goto('/lab?tab=examples');
  await expect(page.getByTestId('cases-count')).toHaveText('Showing 10 of 10 cases');
  await page.getByLabel('Search cases').fill('stop gap');
  await expect(page.getByTestId('cases-count')).toHaveText('Showing 1 of 10 cases matching “stop gap”');
  await page.getByRole('link', { name: /fill\.stop_gap/ }).click();
  await expect(page).toHaveURL(/case=fill\.stop_gap/);
  const view = page.getByTestId('case-view');
  await expect(view.getByRole('heading', { level: 2, name: /A stop gapped through after a halt/ })).toBeVisible();
  await expect(view.getByRole('list', { name: 'The script in words' })).toContainText(
    'Halt on symbol 3, session 1, at 10:30 ET for 15 minutes.',
  );
  await expect(view.getByRole('list', { name: 'The script in words' })).toContainText(
    '10:00 ET, session 1: manual buy of 100 shares of symbol 3 at market, protective stop 49.00.',
  );
  await expect(view.getByTestId('decisive-moment')).toContainText('10:47 ET of session 1 on symbol 3');
  await expect(view.getByRole('list', { name: 'Expectations' }).getByRole('listitem')).toHaveCount(2);
  await expect(
    view.getByRole('link', { name: 'docs/10-paper-execution.md#33-stop-stop-loss-sell-at-s' }),
  ).toHaveAttribute('href', 'http://127.0.0.1:4321/docs/10-paper-execution/#33-stop-stop-loss-sell-at-s');
});

test('examples: Run shows each expectation met or not with the observed value, then Open run', async ({ page }) => {
  await page.goto('/lab?tab=examples&case=fill.stop_gap');
  await page.getByTestId('case-run').click();
  const result = page.getByTestId('case-result');
  await expect(page.getByTestId('case-result-line')).toContainText(
    'PASS · 2 of 2 expectations met · output hash equal',
  );
  await expect(result.getByTestId('expectation')).toHaveCount(2);
  await expect(result.getByTestId('expectation').first()).toContainText('408.163265');
  await expect(page.getByRole('link', { name: /fill\.stop_gap/ })).toContainText('✓');

  await page.goto('/lab?tab=examples&case=fill.limit_touched');
  await page.getByTestId('case-run').click();
  await expect(page.getByTestId('case-result-line')).toContainText('FAIL · 0 of 1 expectation met');
  const row = page.getByTestId('expectation').first();
  await expect(row).toHaveAttribute('data-passed', 'false');
  await expect(row).toContainText('not met');
  await expect(row.getByRole('cell', { name: /filled.*differs/ })).toBeVisible();

  await page.goto('/lab?tab=examples&case=fill.stop_gap');
  await page.getByTestId('case-run').click();
  await page
    .getByTestId('open-run')
    .getByRole('button', { name: /Open run/ })
    .click();
  await expect(page).toHaveURL(/\?run=run_case/);
  await expect(page.getByTestId('case-badge')).toContainText('CASE · fill.stop_gap');
});

test('examples: Step through makes the case the active run and opens the Desk on its symbol', async ({ page }) => {
  await page.goto('/lab?tab=examples&case=fill.stop_gap');
  await page.getByTestId('case-step').click();
  await expect(page).toHaveURL(/\/\?sel=/, { timeout: 15_000 });
  await expect(page.getByTestId('case-badge')).toContainText('CASE · fill.stop_gap');
  // The rail opens Plans filtered to the case's symbol.
  const plans = page.getByRole('navigation', { name: 'Screens' }).getByRole('link', { name: /Plans/ });
  await expect(plans).toHaveAttribute('href', /day=all&q=[A-Z]+/);
  await page.getByTestId('case-badge').click();
  await expect(page).toHaveURL(/tab=examples&case=fill\.stop_gap/);
});

test('examples: a unit case runs but has nothing to step through', async ({ page }) => {
  await page.goto('/lab?tab=examples&case=sizing.zero');
  await expect(page.getByTestId('case-step')).toBeDisabled();
  await page.getByTestId('case-run').click();
  await expect(page.getByTestId('case-result-line')).toContainText('PASS');
  await expect(page.getByText("The unit test's worked numbers")).toBeVisible();
});

test('examples: keyboard — search, j/k between cases, Enter opens, Run by keyboard', async ({ page }) => {
  await page.goto('/lab?tab=examples');
  await page.getByLabel('Search cases').focus();
  await page.keyboard.type('order');
  await page.keyboard.press('Tab');
  await expect(page.locator('[data-case="order.bracket"]')).toBeFocused();
  await page.keyboard.press('j');
  await expect(page.locator('[data-case="order.cancel"]')).toBeFocused();
  await page.keyboard.press('k');
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/case=order\.bracket/);
  await page.getByTestId('case-run').focus();
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('case-result-line')).toContainText('PASS');
});

test('backtests: an override, a sweep of two points, the sweep table with trials and the deflated Sharpe', async ({
  page,
}) => {
  await page.goto('/lab?tab=backtests');
  const form = page.getByRole('form', { name: 'Start a backtest' });
  await form.getByLabel('Seeds', { exact: true }).fill('4');
  await form.getByLabel('Sessions per seed').fill('5');
  await expect(form.getByTestId('backtest-burn-in')).toHaveAttribute('placeholder', /^\d+$/);
  await form.getByRole('button', { name: 'Add override' }).click();
  await form.getByLabel('Override 1 key').fill('policy.max_open_postions');
  await form.getByLabel('Value').first().fill('1');
  await form.getByRole('button', { name: 'Add sweep key' }).click();
  await form.getByLabel('Sweep 1 key').fill('strategies.orb_long.target_r');
  await form.getByLabel('Values, comma-separated').fill('1.5, 2.5');
  await expect(form.getByTestId('grid-points')).toHaveText('2 grid points · at most 64');
  await form.getByRole('button', { name: 'Start sweep (2 reports)' }).click();
  await expect(form.getByText(/Unknown key; did you mean policy\.max_open_positions/)).toBeVisible();
  await form.getByLabel('Override 1 key').fill('policy.max_open_positions');
  await form.getByRole('button', { name: 'Start sweep (2 reports)' }).click();
  await expect(page).toHaveURL(/sweep=sw_new/);
  const view = page.getByTestId('sweep-view');
  await expect(view).toBeVisible({ timeout: 15_000 });
  const table = view.getByRole('table', { name: /Sweep sw_new/ });
  await expect(table.locator('tbody tr')).toHaveCount(2);
  await expect(view.getByTestId('sweep-trials')).toContainText('2 grid points');
  await expect(table.getByRole('columnheader', { name: 'Deflated Sharpe' })).toBeVisible();
  await expect(table.getByRole('columnheader', { name: 'Trials' })).toBeVisible();
});

test('backtests: paired comparison by seed, and the refusal with the unpaired choice', async ({ page }) => {
  // Two reports with the same seeds: start one like bt_fixture01 (seeds 1–20, 20 sessions).
  await page.goto('/lab?tab=backtests');
  const form = page.getByRole('form', { name: 'Start a backtest' });
  await form.getByRole('button', { name: 'Start backtest' }).click();
  await expect(page.getByRole('table', { name: 'Backtests' })).toContainText('bt_new000001');
  await page.getByLabel('Report A').selectOption('bt_fixture01');
  await page.goto('/lab?tab=backtests&pair=bt_fixture01,bt_new000001');
  const v = page.getByTestId('pair-view');
  await expect(v).toBeVisible({ timeout: 15_000 });
  await expect(v.getByTestId('pair-metrics').locator('tbody tr')).toHaveCount(4);
  await expect(v.getByRole('table', { name: 'Net return' }).locator('tbody tr')).toHaveCount(20);
  // Different seeds: refused, with the unpaired choice.
  await page.goto('/lab?tab=backtests&pair=bt_fixture01,bt_k3v9m2x7p4q1');
  await expect(page.getByText('These reports cannot be paired.')).toBeVisible({ timeout: 15_000 });
  await page.getByRole('button', { name: 'Compare unpaired' }).click();
  await expect(page.getByTestId('pair-view')).toContainText('Unpaired comparison');
});

test('paging: lists say how many of how many are shown', async ({ page }) => {
  await page.goto('/lab');
  await expect(
    page.getByRole('table', { name: 'Runs' }).locator('..').locator('..').getByTestId('table-count'),
  ).toContainText(/Showing \d+ of \d+/);
  await page.goto('/orders');
  await expect(page.getByTestId('table-count').first()).toContainText(/Showing \d+ of \d+/);
});

test('market preset null shows the NULL mark and notice in the forms', async ({ page }) => {
  await page.goto('/lab?tab=backtests');
  await page.getByTestId('backtest-market-preset').selectOption('null');
  await expect(page.getByTestId('null-market-form-note')).toContainText('Null market: every directional term');
});

for (const theme of ['dark', 'light'] as const) {
  test(`axe and screenshots of the new screens, ${theme}`, async ({ page }) => {
    await setTheme(page, theme);
    await page.goto('/lab?tab=examples&case=fill.stop_gap');
    await expect(page.getByTestId('case-view')).toBeVisible();
    expect(await seriousViolations(page)).toEqual([]);
    await shots(page, 'examples-case');
    await page.getByTestId('case-run').click();
    await expect(page.getByTestId('case-result')).toBeVisible();
    expect(await seriousViolations(page)).toEqual([]);
    await shots(page, 'examples-result');
    await page.goto('/lab?tab=examples&case=fill.limit_touched');
    await page.getByTestId('case-run').click();
    await expect(page.getByTestId('case-result')).toBeVisible();
    expect(await seriousViolations(page)).toEqual([]);
    await shots(page, 'examples-failed');

    await page.goto('/lab?tab=backtests');
    const form = page.getByRole('form', { name: 'Start a backtest' });
    await form.getByRole('button', { name: 'Add override' }).click();
    await form.getByRole('button', { name: 'Add sweep key' }).click();
    await page.getByTestId('backtest-market-preset').selectOption('null');
    expect(await seriousViolations(page)).toEqual([]);
    await shots(page, 'backtests-methods');
    await form.getByLabel('Sweep 1 key').fill('strategies.orb_long.target_r');
    await form.getByLabel('Values, comma-separated').fill('1.5, 2, 2.5');
    await form.getByRole('button', { name: /Start sweep/ }).click();
    await expect(page.getByTestId('sweep-view')).toBeVisible({ timeout: 15_000 });
    expect(await seriousViolations(page)).toEqual([]);
    await shots(page, 'sweep');

    await page.goto('/lab?tab=backtests');
    await form.getByRole('button', { name: 'Start backtest' }).click();
    await expect(page.getByRole('table', { name: 'Backtests' })).toContainText('bt_new000005');
    await page.goto('/lab?tab=backtests&pair=bt_fixture01,bt_new000005');
    await expect(page.getByTestId('pair-view')).toBeVisible({ timeout: 15_000 });
    expect(await seriousViolations(page)).toEqual([]);
    await shots(page, 'pair');

    await page.goto('/lab?tab=examples&case=fill.stop_gap');
    await page.getByTestId('case-step').click();
    await expect(page.getByTestId('case-badge')).toBeVisible({ timeout: 15_000 });
    expect(await seriousViolations(page)).toEqual([]);
    await shots(page, 'step-through-desk');
  });
}
