import { type APIRequestContext, expect, type Page, test } from '@playwright/test';
import { runBody, SESSIONS } from './run-body.ts';

/**
 * The console against the real `artha` binary (playwright.config.ts, project `real`). One paper run is shared by
 * the whole file, in order: commands while it is paused at the first scans (manual order and its gate decision,
 * cancel, close, kill switch), then it is played unpaced to its end and every screen is checked for real data, then
 * Lab runs a backtest, creates a second run, compares and deletes. Everything is on the synthetic market.
 */
test.describe.configure({ mode: 'serial' });

const API = '/api/v1';
let runId = '';
let ticker = '';

async function data<T>(request: APIRequestContext, path: string): Promise<T> {
  const r = await request.get(`${API}${path}`);
  expect(r.ok(), `GET ${path}: ${r.status()}`).toBe(true);
  return ((await r.json()) as { data: T }).data;
}

async function clockStatus(request: APIRequestContext): Promise<string> {
  return (await data<{ status: string }>(request, `/runs/${runId}/clock`)).status;
}

/** Steps the clock with the transport button and waits for the virtual clock to move. */
async function stepWithButton(page: Page, name: 'Step one minute' | 'Step to the next scan'): Promise<void> {
  const clock = page.getByTestId('virtual-clock');
  const before = (await clock.textContent()) ?? '';
  await page.getByRole('button', { name }).click();
  await expect(clock).not.toHaveText(before);
}

test('a paper run starts from the forced-trend body; a second one is refused while it can step', async ({
  request,
}) => {
  // A data dir reused by `make e2e` may still hold a live run: stop it first.
  const current = await request.get(`${API}/runs/current/clock`);
  if (current.ok()) {
    const st = ((await current.json()) as { data: { status: string } }).data.status;
    if (['created', 'running', 'paused'].includes(st))
      await request.post(`${API}/runs/current/clock`, { data: { action: 'stop' } });
  }
  const created = await request.post(`${API}/runs`, { data: runBody() });
  expect(created.status()).toBeLessThan(300);
  runId = ((await created.json()) as { data: { config: { id: string } } }).data.config.id;
  expect(runId).toMatch(/^run_/);
  const again = await request.post(`${API}/runs`, { data: runBody() });
  expect(again.status()).toBe(409);
  expect(await clockStatus(request)).toBe('created');
});

test('Desk: the transport steps to the first scan, the screener fills, a manual order gets its gate decision', async ({
  page,
}) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1, name: 'Desk' })).toBeVisible();
  await expect(page.getByText(runId.slice(0, 8))).toBeVisible();
  // A step sent outside the page reaches it on the `clock` channel (nothing here refetches the clock).
  const clock = page.getByTestId('virtual-clock');
  const before = (await clock.textContent()) ?? '';
  await page.waitForTimeout(500); // the socket subscribes after the first render
  const step = await page.request.post(`${API}/runs/${runId}/clock`, { data: { action: 'step', step: 'bucket' } });
  expect(step.status()).toBe(202);
  await expect(clock).not.toHaveText(before);
  // Premarket, the open, then scans until the screener has candidates (the first scan is at 09:45 ET).
  const rows = page.getByRole('table', { name: /Screener/ }).locator('tbody tr');
  for (let i = 0; i < 8 && (await rows.count()) === 0; i++) {
    await stepWithButton(page, 'Step to the next scan');
    await page.waitForTimeout(300);
  }
  await expect(rows.first()).toBeVisible();
  await expect(page.getByTestId('scan-as-of')).toHaveText(/^Scan \d\d:\d\d ET · \d+ symbols$/);
  // The top candidate (selected by default) by its ticker, as the engine ranked it.
  const scan = await data<{ candidates: { ticker: string; eligible: boolean }[] }>(
    page.request,
    `/runs/${runId}/screener`,
  );
  ticker = scan.candidates.find((c) => c.eligible)?.ticker ?? '';
  expect(ticker).toMatch(/^Z[A-Z0-9]+$/);
  await expect(rows.first()).toContainText(ticker);
  await expect(page.getByTestId('symbol-chart')).toBeVisible();

  const form = page.getByTestId('order-form');
  await form.locator('summary').click();
  await form.getByLabel('Quantity').fill('10');
  await form.getByLabel('Type').selectOption('market');
  const last = Number((await data<{ last: number }>(page.request, `/runs/${runId}/symbols/${ticker}`)).last);
  await form.getByLabel('Stop', { exact: true }).fill((Math.floor(last * 0.97 * 100) / 100).toFixed(2));
  await form.getByRole('button', { name: 'Send paper order' }).click();
  const decision = page.getByTestId('gate-decision');
  await expect(decision).toContainText(`Sent: BUY 10 ${ticker}`);
  // The gate decides at the next kernel step; the decision arrives on the `decisions` channel.
  await stepWithButton(page, 'Step one minute');
  await expect(decision).toContainText('APPROVED', { timeout: 15_000 });
  await expect(decision.getByRole('table', { name: /Gate checks/ })).toBeVisible();
});

test('Orders: the protective stop is working and can be cancelled', async ({ page }) => {
  await page.goto('/orders');
  const table = page.getByRole('table', { name: 'Orders' });
  await expect(table.locator('tbody tr').first()).toBeVisible();
  const stop = table.locator('tbody tr', { hasText: 'Stop loss' }).first();
  await expect(stop).toContainText(ticker);
  await stop.click();
  const panel = page.getByTestId('order-panel');
  const cancel = panel.getByRole('button', { name: 'Cancel order' });
  await expect(cancel).toBeEnabled();
  await cancel.click();
  await expect(page.locator('output')).toContainText(/Cancel requested for order \d+/);
  await stepWithButton(page, 'Step one minute');
  await expect(stop).toContainText('CANCELLED', { timeout: 15_000 });
});

test('Portfolio: the position shows with live cash, and closes at market', async ({ page }) => {
  await page.goto('/portfolio');
  await expect(page.getByTestId('cash-settled')).not.toHaveText('');
  const positions = page.getByRole('table', { name: 'Positions' });
  const close = positions.getByRole('button', { name: `Close ${ticker}` });
  await expect(close).toBeVisible();
  await close.click();
  const dialog = page.getByRole('dialog', { name: `Close ${ticker} at market?` });
  await dialog.getByRole('button', { name: 'Close at market' }).click();
  await expect(page.locator('output')).toContainText(`Close requested for ${ticker}`);
  await stepWithButton(page, 'Step one minute');
  await expect(positions.getByRole('button', { name: `Close ${ticker}` })).toHaveCount(0, { timeout: 15_000 });
});

test('kill switch: engaged after confirmation, then re-armed', async ({ page }) => {
  await page.goto('/portfolio');
  await page.getByTestId('kill-switch').click();
  const engage = page.getByRole('dialog', { name: 'Engage the kill switch?' });
  await engage.getByRole('button', { name: 'Engage kill switch' }).click();
  await stepWithButton(page, 'Step one minute');
  await expect(page.getByText('KILL ENGAGED')).toBeVisible({ timeout: 15_000 });
  await page.getByTestId('kill-switch').click();
  const rearm = page.getByRole('dialog', { name: 'Re-arm the kill switch?' });
  await rearm.getByRole('button', { name: 'Re-arm' }).click();
  await stepWithButton(page, 'Step one minute');
  await expect(page.getByText('KILL ENGAGED')).toHaveCount(0, { timeout: 15_000 });
});

test('the run plays unpaced to its end; the console shows it completed and stops offering the clock', async ({
  page,
}) => {
  await page.goto('/');
  const r = await page.request.post(`${API}/runs/${runId}/clock`, { data: { action: 'play', speed: 0 } });
  expect(r.status()).toBe(202);
  await expect.poll(() => clockStatus(page.request), { timeout: 60_000, intervals: [500] }).toBe('completed');
  const clock = await data<{ sessions_done: number }>(page.request, `/runs/${runId}/clock`);
  expect(clock.sessions_done).toBe(SESSIONS);
  await page.reload();
  await expect(page.getByTestId('run-ended')).toContainText('COMPLETED');
  await expect(page.getByTestId('clock-play')).toHaveCount(0);
  await expect(page.getByTestId('kill-switch')).toBeDisabled();
});

test('Plans: a funded plan shows its trail with allocation, gate decision, orders and fills', async ({ page }) => {
  const plans = await data<{ id: number; status: string }[]>(page.request, `/runs/${runId}/plans?limit=500`);
  const closed = plans.find((p) => p.status === 'closed');
  expect(closed, 'a closed plan exists').toBeTruthy();
  await page.goto(`/plans?day=all&plan=${closed?.id}`);
  const trail = page.getByTestId('plan-trail');
  await expect(trail).toContainText(`Plan ${closed?.id}`);
  await expect(trail.locator('#trail-size')).toContainText(/Binding|binding/);
  await expect(trail.locator('#trail-decision')).toContainText('APPROVED');
  await expect(trail.locator('#trail-orders')).toContainText(/entry/i);
  await expect(trail.locator('#trail-fills')).not.toContainText(/No fill/);
  await expect(trail.locator('#trail-resolution')).toBeVisible();
  // The table shows tickers, never raw symbol ids.
  const table = page.getByRole('table', { name: 'Plans' });
  await expect(table.locator('tbody tr').first()).toContainText(/Z[A-Z0-9]{2,}/);
});

test('Orders: orders and their fills', async ({ page }) => {
  await page.goto('/orders');
  const table = page.getByRole('table', { name: 'Orders' });
  await expect(table.locator('tbody tr', { hasText: 'FILLED' }).first()).toBeVisible();
  await table.locator('tbody tr', { hasText: 'FILLED' }).first().click();
  await expect(page.getByTestId('order-panel')).toContainText(/Fills?/);
  await expect(page.getByTestId('order-panel').getByRole('table').first()).toBeVisible();
});

test('Portfolio: cash, buckets and the cash ledger', async ({ page }) => {
  await page.goto('/portfolio');
  await expect(page.getByTestId('cash-settled')).toHaveText(/\d/);
  await expect(page.getByTestId('cash-unsettled')).toHaveText(/\d/);
  await expect(page.getByTestId('buckets')).toContainText('Afternoon');
  const ledger = page.getByRole('table', { name: 'Cash ledger' });
  await expect(ledger.locator('tbody tr').first()).toBeVisible();
  expect(await ledger.locator('tbody tr').count()).toBeGreaterThan(2);
});

test('Evaluation: headline tiles, equity and daily results from the run', async ({ page }) => {
  const summary = await data<{ overall: { trades: number } }>(page.request, `/runs/${runId}/evaluation`);
  expect(summary.overall.trades).toBeGreaterThan(0);
  await page.goto('/evaluation');
  await expect(page.getByRole('heading', { level: 1, name: 'Evaluation' })).toBeVisible();
  const tiles = page.locator('[data-testid^="tile-"]');
  await expect(tiles.first()).toBeVisible();
  expect(await tiles.count()).toBeGreaterThanOrEqual(8);
  await expect(page.getByText(`${summary.overall.trades} wins`).or(page.getByText(/\d+ wins/))).toBeVisible();
  await expect(page.getByText(/points · drawdown shaded beneath/)).toBeVisible();
  await page.getByText('Daily results as a table').click();
  await expect(page.getByRole('table', { name: 'Net result per session' }).locator('tbody tr')).toHaveCount(SESSIONS);
});

test('Symbol: chart, panes and features for a real ticker', async ({ page }) => {
  await page.goto(`/symbol/${ticker}`);
  await expect(page.getByRole('heading', { level: 1, name: `Symbol ${ticker}` })).toBeVisible();
  await expect(page.getByTestId('symbol-chart')).toBeVisible();
  await expect(page.getByRole('table', { name: /Daily features/ })).toBeVisible();
});

test('Settings: the run configuration as the engine merged it', async ({ page }) => {
  await page.goto('/settings');
  await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible();
  await expect(page.locator('main')).toContainText(runId);
  await expect(page.locator('main')).toContainText('COMPLETED');
});

test('Lab: a backtest runs with progress and its report opens', async ({ page }) => {
  await page.goto('/lab?tab=backtests');
  const form = page.getByRole('form', { name: 'Start a backtest' });
  await form.getByLabel('First seed').fill('1');
  await form.getByLabel('Seeds', { exact: true }).fill('2');
  await form.getByLabel('Sessions per seed').fill('1');
  await form.getByLabel(/^Label/).fill('e2e backtest');
  await form.getByRole('button', { name: 'Start backtest' }).click();
  const row = page
    .getByRole('table', { name: 'Backtests' })
    .getByRole('row', { name: /e2e backtest/ })
    .first();
  await expect(row).toBeVisible();
  await expect(row).toContainText('2 of 2 seeds', { timeout: 60_000 });
  await expect(row).toContainText('COMPLETED');
  await row.click();
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/report=bt_/);
  await expect(page.getByTestId('synthetic-notice')).toBeVisible();
  await expect(page.getByRole('table', { name: 'Results per seed' }).locator('tbody tr')).toHaveCount(2);
});

test('Lab: a new paper run, compare two runs, delete the first', async ({ page }) => {
  await page.goto('/lab');
  await page.getByRole('button', { name: 'New paper run' }).click();
  const form = page.getByRole('form', { name: 'New paper run' });
  await form.getByLabel('Sessions').fill('1');
  await form.getByLabel('Universe size').fill('50');
  await form.getByRole('button', { name: 'Create and open Desk' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Desk' })).toBeVisible();
  const runs = await data<{ config: { id: string } }[]>(page.request, '/runs');
  const second = runs.map((r) => r.config.id).find((id) => id !== runId);
  expect(second).toBeTruthy();

  await page.goto('/lab');
  const table = page.getByRole('table', { name: 'Runs' });
  await page.getByRole('checkbox', { name: `Compare ${runId}` }).click();
  await page.getByRole('checkbox', { name: `Compare ${second}` }).click();
  await page.getByRole('button', { name: 'Compare 2/2' }).click();
  await expect(page.getByTestId('compare-table').getByRole('row', { name: /Trades/ })).toBeVisible();
  await page.getByRole('button', { name: '← All runs' }).click();

  await table.getByRole('row', { name: new RegExp(runId) }).click();
  await page.getByRole('button', { name: 'Delete…' }).click();
  const dlg = page.getByRole('dialog', { name: 'Delete this run?' });
  await dlg.getByRole('button', { name: 'Delete run' }).click();
  await expect(dlg).toBeHidden();
  await expect(table).not.toContainText(runId);
  const gone = await page.request.get(`${API}/runs/${runId}`);
  expect(gone.status()).toBe(404);
});
