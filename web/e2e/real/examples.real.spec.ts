import AxeBuilder from '@axe-core/playwright';
import { type APIRequestContext, expect, test } from '@playwright/test';

/**
 * WP-46c against the real `artha` binary (project `real`), on the synthetic market: three cases run from Lab ›
 * Examples (a plan, a fill and a risk rejection) with every expectation met and the table matching the server's
 * expectations; Open run and Step through (the case's run paused at its decisive moment, the CASE mark in the global
 * bar); a sweep of two grid points from the backtest form; and the paired comparison of the two points.
 */
test.describe.configure({ mode: 'serial' });

const API = '/api/v1';
const CASES = ['playbook.orb_target', 'fill.stop_gap', 'risk.daily_loss_limit'];

async function data<T>(request: APIRequestContext, path: string): Promise<T> {
  const r = await request.get(`${API}${path}`);
  expect(r.ok(), `GET ${path}: ${r.status()}`).toBe(true);
  return ((await r.json()) as { data: T }).data;
}

/** Stops a live paper run (only one may step at a time; Step through needs none live). */
async function stopLiveRun(request: APIRequestContext): Promise<void> {
  const current = await request.get(`${API}/runs/current/clock`);
  if (!current.ok()) return;
  const st = ((await current.json()) as { data: { status: string } }).data.status;
  if (['created', 'running', 'paused'].includes(st))
    await request.post(`${API}/runs/current/clock`, { data: { action: 'stop' } });
}

let sweepId = '';

test('three cases from the Examples tab: every expectation met, as the server states them', async ({
  page,
  request,
}) => {
  await stopLiveRun(request);
  const list = await data<{ id: string }[]>(request, '/cases?limit=500');
  expect(list.length).toBeGreaterThanOrEqual(160);
  await page.goto('/lab?tab=examples');
  await expect(page.getByTestId('cases-count')).toHaveText(`Showing ${list.length} of ${list.length} cases`);
  for (const id of CASES) {
    const detail = await data<{ expectations: unknown[] }>(request, `/cases/${id}`);
    await page.goto(`/lab?tab=examples&case=${id}`);
    await expect(page.getByTestId('case-view')).toBeVisible();
    await page.getByTestId('case-run').click();
    await expect(page.getByTestId('case-result-line')).toContainText(
      `PASS · ${detail.expectations.length} of ${detail.expectations.length} expectation`,
      { timeout: 30_000 },
    );
    await expect(page.getByTestId('expectation')).toHaveCount(detail.expectations.length);
    await expect(page.locator('[data-testid="expectation"][data-passed="false"]')).toHaveCount(0);
    await expect(page.getByTestId('case-result')).toContainText('✓ equal');
  }
  // The risk case has a control run (the same plan approved).
  await expect(page.getByTestId('open-run').getByRole('link', { name: 'Control run' })).toBeVisible();
  const axe = await new AxeBuilder({ page }).analyze();
  expect(axe.violations.filter((v) => v.impact === 'serious' || v.impact === 'critical').map((v) => v.id)).toEqual([]);
});

test('Open run shows the stored case run with its CASE mark', async ({ page }) => {
  await page.goto('/lab?tab=examples&case=fill.stop_gap');
  await page.getByTestId('case-run').click();
  await expect(page.getByTestId('case-result-line')).toContainText('PASS', { timeout: 30_000 });
  await page
    .getByTestId('open-run')
    .getByRole('button', { name: /Open run/ })
    .click();
  await expect(page).toHaveURL(/\?run=run_[a-z0-9]+&sel=[A-Z]+/);
  await expect(page.getByTestId('case-badge')).toContainText('CASE · fill.stop_gap');
});

test('Step through: the case paused just after its decisive minute, on its symbol', async ({ page, request }) => {
  await stopLiveRun(request);
  await page.goto('/lab?tab=examples&case=fill.stop_gap');
  await expect(page.getByTestId('decisive-moment')).toContainText('10:47 ET of session 1 on symbol 3');
  await page.getByTestId('case-step').click();
  await expect(page).toHaveURL(/\/\?sel=[A-Z]+$/, { timeout: 60_000 });
  await expect(page.getByTestId('case-badge')).toContainText('CASE · fill.stop_gap');
  const clock = await data<{ minute_of_session: number; status: string; paused: boolean }>(
    request,
    '/runs/current/clock',
  );
  expect(clock.minute_of_session).toBe(78);
  expect(clock.paused).toBe(true);
  // The stop's fill of minute 77 (10:47 ET) is there: the sell at the reopening bar's open.
  const fills = await data<{ side: string; px: number; ts: string }[]>(request, '/runs/current/fills');
  expect(fills.some((f) => f.side === 'sell' && Math.abs(f.px - 47) < 1e-9 && f.ts.endsWith('T15:47:00.000Z'))).toBe(
    true,
  );
  await stopLiveRun(request);
});

test('a sweep of two grid points from the backtest form', async ({ page }) => {
  await page.goto('/lab?tab=backtests');
  const form = page.getByRole('form', { name: 'Start a backtest' });
  await form.getByLabel('Seeds', { exact: true }).fill('2');
  await form.getByLabel('Sessions per seed').fill('2');
  await form.getByLabel('Universe size').fill('20');
  await form.getByTestId('backtest-burn-in').fill('0');
  await form.getByLabel(/^Label/).fill('e2e sweep');
  await form.getByTestId('backtest-preset').selectOption('exercise');
  await form.getByRole('button', { name: 'Add sweep key' }).click();
  await form.getByLabel('Sweep 1 key').fill('strategies.orb_long.target_r');
  await form.getByLabel('Values, comma-separated').fill('1.5, 2.5');
  await form.getByRole('button', { name: 'Start sweep (2 reports)' }).click();
  await expect(page).toHaveURL(/sweep=sw_[a-z0-9]+/);
  sweepId = new URL(page.url()).searchParams.get('sweep') ?? '';
  const view = page.getByTestId('sweep-view');
  await expect(view).toBeVisible({ timeout: 60_000 });
  const table = view.getByRole('table', { name: /Sweep sw_/ });
  await expect(table.locator('tbody tr')).toHaveCount(2);
  await expect(table.locator('tbody')).toContainText('1.5');
  await expect(table.locator('tbody')).toContainText('2.5');
  await expect(view.getByTestId('sweep-trials')).toContainText('2 grid points');
  await expect(view.getByTestId('synthetic-notice')).toBeVisible();
});

test('the paired comparison of the two sweep points', async ({ page, request }) => {
  const sw = await data<{ points: { report_id: string }[] }>(request, `/backtests/sweeps/${sweepId}`);
  const [a, b] = sw.points.map((p) => p.report_id);
  await page.goto(`/lab?tab=backtests&pair=${a},${b}`);
  const v = page.getByTestId('pair-view');
  await expect(v).toBeVisible({ timeout: 30_000 });
  await expect(v).toContainText('Paired comparison');
  await expect(v.getByTestId('pair-metrics').locator('tbody tr')).toHaveCount(4);
  await expect(v.getByRole('table', { name: 'Net return' }).locator('tbody tr')).toHaveCount(2);
});
