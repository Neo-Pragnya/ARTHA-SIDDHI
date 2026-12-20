import { expect, test } from '@playwright/test';
import { noSidewaysScroll, reset, seriousViolations, setTheme, shoot } from './wp22-helpers.ts';

test.beforeEach(async ({ page }) => {
  await reset(page);
});

test('runs: keyboard selection opens a stored run in Evaluation', async ({ page }) => {
  await page.goto('/lab');
  await expect(page.getByRole('heading', { level: 1, name: 'Lab' })).toBeVisible();
  const table = page.getByRole('table', { name: 'Runs' });
  await expect(table.locator('tbody tr')).toHaveCount(26);
  await table.locator('tbody tr:not([data-placeholder])').first().focus();
  await page.keyboard.press('j');
  await expect(page).toHaveURL(/sel=run_bt0000000021/);
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/\/evaluation\?run=run_bt0000000021$/);
  await expect(page.getByRole('heading', { level: 1, name: 'Evaluation' })).toBeVisible();
});

test('runs: compare two side by side, with "n too small" where a run lacks trades', async ({ page }) => {
  await page.goto('/lab?mode=paper');
  await page.getByRole('checkbox', { name: 'Compare run_p4c8e2a7b1d3' }).click();
  await expect(page.getByRole('checkbox', { name: 'Compare run_p4c8e2a7b1d3' })).toBeChecked();
  await page.getByRole('checkbox', { name: 'Compare run_q9w2e7r5t1y6' }).click();
  await expect(page.getByRole('checkbox', { name: 'Compare run_q9w2e7r5t1y6' })).toBeChecked();
  await expect(page).toHaveURL(/cmp=run_p4c8e2a7b1d3%2Crun_q9w2e7r5t1y6|cmp=run_p4c8e2a7b1d3,run_q9w2e7r5t1y6/);
  await page.getByRole('button', { name: 'Compare 2/2' }).click();
  const t = page.getByTestId('compare-table');
  await expect(t).toBeVisible();
  await expect(t.getByRole('row', { name: /Trades/ })).toContainText('−218');
  await expect(t.getByRole('row', { name: /Win rate/ })).toContainText('n too small');
  await expect(page.getByText('policy.risk_per_trade')).toBeVisible();
  await page.getByRole('button', { name: '← All runs' }).click();
  await expect(page.getByRole('table', { name: 'Runs' })).toBeVisible();
});

test('new paper run: validation, overrides as a diff, then the Desk', async ({ page }) => {
  await page.goto('/lab');
  await page.getByRole('button', { name: 'New paper run' }).click();
  await expect(page).toHaveURL(/new=1/);
  const form = page.getByRole('form', { name: 'New paper run' });
  await expect(form.getByTestId('overrides-diff')).toContainText('No overrides');
  await form.getByLabel('Sessions', { exact: true }).fill('0');
  await form.getByRole('button', { name: 'Create and open Desk' }).click();
  await expect(form.getByText('Between 1 and 250 sessions.')).toBeVisible();
  await expect(form.getByLabel('Sessions', { exact: true })).toBeFocused();
  await form.getByLabel('Sessions', { exact: true }).fill('3');
  await form.getByLabel('Universe size').fill('60');
  await form.getByRole('button', { name: /Edit policy fields/ }).click();
  await form.getByLabel('risk per trade').fill('0.0025');
  const diff = form.getByTestId('overrides-diff');
  await expect(diff).toContainText('policy.risk_per_trade');
  await expect(diff).toContainText('0.0025');
  await expect(diff).toContainText('market.universe_size');
  await form.getByRole('button', { name: 'Create and open Desk' }).click();
  await expect(page).toHaveURL(/\/$/);
  await expect(page.getByRole('heading', { level: 1, name: 'Desk' })).toBeVisible();
});

test('delete asks first and removes the run', async ({ page }) => {
  await page.goto('/lab?mode=paper&sel=run_q9w2e7r5t1y6');
  await page.getByRole('button', { name: 'Delete…' }).click();
  const dlg = page.getByRole('dialog', { name: 'Delete this run?' });
  await expect(dlg).toBeVisible();
  await dlg.getByRole('button', { name: 'Delete run' }).click();
  await expect(dlg).toBeHidden();
  await expect(page.getByRole('table', { name: 'Runs' })).not.toContainText('run_q9w2e7r5t1y6');
});

test('backtests: start, poll progress, open the report', async ({ page }) => {
  await page.goto('/lab?tab=backtests');
  const form = page.getByRole('form', { name: 'Start a backtest' });
  await form.getByLabel('First seed').fill('1000');
  await expect(form.getByText(/held out/)).toBeVisible();
  await form.getByLabel('First seed').fill('41');
  await form.getByLabel('Seeds', { exact: true }).fill('6');
  await form.getByLabel('Sessions per seed').fill('5');
  await form.getByLabel(/^Label/).fill('E2E sweep');
  await form.getByRole('button', { name: 'Start backtest' }).click();
  const table = page.getByRole('table', { name: 'Backtests' });
  const row = table.getByRole('row', { name: /E2E sweep/ });
  await expect(row).toBeVisible();
  await expect(row).toContainText(/RUNNING|COMPLETED/);
  await row.click();
  await table.locator('tbody tr[aria-selected="true"]').focus();
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/report=bt_new/);
  await expect(page.getByTestId('synthetic-notice')).toContainText('synthetic market');
  await expect(page.getByText('COMPLETED').first()).toBeVisible({ timeout: 15_000 });
  await expect(page.getByTestId('dsr')).toContainText('N=4 configurations tried');
  await expect(page.getByRole('table', { name: 'Results per seed' }).locator('tbody tr')).toHaveCount(6);
});

test('report view: spread, pooled attribution, calibration and truth', async ({ page }) => {
  await page.goto('/lab?tab=backtests&report=bt_fixture01');
  await expect(page.getByTestId('synthetic-notice')).toBeVisible();
  await expect(page.getByRole('table', { name: 'Across-seed spread of the headline metrics' })).toContainText(
    'Net return',
  );
  await expect(page.getByRole('table', { name: 'Pooled attribution' })).toBeVisible();
  await expect(page.getByTestId('calibration-n')).toBeVisible();
  await expect(page.getByTestId('truth-n')).toContainText('400 sessions scored');
});

test('truth tab: empty for the active run, scored for a completed one', async ({ page }) => {
  await page.goto('/lab?tab=truth');
  await expect(page.getByText('No completed session to score yet.')).toBeVisible();
  await page.getByLabel('Run to score').selectOption('run_p4c8e2a7b1d3');
  await expect(page).toHaveURL(/truth=run_p4c8e2a7b1d3/);
  await expect(page.getByRole('table', { name: /Confusion matrix/ })).toBeVisible();
});

test('empty and error fixtures', async ({ page }) => {
  await page.goto('/lab?fixture=empty');
  await expect(page.getByText('No runs yet.')).toBeVisible();
  await page.goto('/lab?tab=backtests&fixture=empty');
  await expect(page.getByText('No backtests yet.')).toBeVisible();
  await page.goto('/lab?fixture=error');
  await expect(page.getByRole('alert').first()).toContainText(/Request req_/);
  await page.goto('/lab?tab=backtests&report=bt_fixture01&fixture=error');
  await expect(page.getByRole('alert')).toBeVisible();
});

for (const theme of ['dark', 'light'] as const) {
  test(`axe has no serious or critical violations (${theme})`, async ({ page }) => {
    await setTheme(page, theme);
    for (const path of [
      '/lab',
      '/lab?new=1',
      '/lab?compare=run_p4c8e2a7b1d3,run_q9w2e7r5t1y6',
      '/lab?tab=backtests',
      '/lab?tab=backtests&report=bt_fixture01',
      '/lab?tab=truth&truth=run_p4c8e2a7b1d3',
      '/lab?fixture=empty',
      '/lab?fixture=error',
    ]) {
      await page.goto(path);
      await expect(page.getByRole('heading', { level: 1, name: 'Lab' })).toBeVisible();
      await page.waitForTimeout(400);
      expect(await seriousViolations(page), path).toEqual([]);
    }
  });
}

for (const width of [1280, 1920]) {
  test(`no sideways scroll at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    for (const path of [
      '/lab',
      '/lab?new=1',
      '/lab?tab=backtests&report=bt_fixture01',
      '/lab?tab=truth&truth=run_p4c8e2a7b1d3',
    ]) {
      await page.goto(path);
      await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
      await noSidewaysScroll(page, `${path} at ${width}`);
    }
  });
}

test('screenshots for review', async ({ page }) => {
  for (const theme of ['dark', 'light'] as const) {
    await page.addInitScript((t) => localStorage.setItem('as.theme', t), theme);
    const shots: [string, string][] = [
      ['/lab', 'lab-runs'],
      ['/lab?new=1&mode=paper', 'lab-new-run'],
      ['/lab?compare=run_p4c8e2a7b1d3,run_q9w2e7r5t1y6', 'lab-compare'],
      ['/lab?tab=backtests', 'lab-backtests'],
      ['/lab?tab=backtests&report=bt_fixture01', 'lab-report'],
      ['/lab?tab=truth&truth=run_p4c8e2a7b1d3', 'lab-truth'],
    ];
    for (const [path, name] of shots) {
      await page.goto(path);
      await expect(page.getByRole('heading', { level: 1, name: 'Lab' })).toBeVisible();
      await shoot(page, `${name}-${theme}`);
    }
  }
});
