import AxeBuilder from '@axe-core/playwright';
import { type APIRequestContext, expect, type Page, test } from '@playwright/test';
import { defaultRunBody, SEED, SESSIONS, UNIVERSE } from './run-body.ts';

/**
 * The console against the real `artha` binary (playwright.config.ts, project `real`), in order, on the synthetic
 * market:
 *
 * (a) A default-configuration run, played unpaced to its end. Every screen is checked against what the server
 *     really produced: real and shadow plans as the server lists them (a shadow plan shows a marked row, shadow
 *     reason and resolution, no size or gate sections), abstentions and their links, and the burn-in summary in the
 *     calibration panel. With 20 burn-in sessions (WP-47) seed 7's three reported sessions have no setup at all:
 *     no real or shadow plan, every abstention `no_setup`; the screens then show their empty states. axe checks
 *     every screen in both themes.
 * (b) An exercise-preset run created through the Lab form: commands while it is paused at the first scans (manual
 *     order and its gate decision, cancel, close, kill switch), then played unpaced to its end; every screen shows
 *     orders, fills, a ledger and trades, the EXERCISE mark sits in the global bar and the exercise notice is the
 *     server's. axe again in both themes. Then Lab runs an exercise backtest, compares the two runs and deletes (a).
 */
test.describe.configure({ mode: 'serial' });

const API = '/api/v1';
const THEMES = ['dark', 'light'] as const;
let runA = '';
let runB = '';
let tickerA = '';
let ticker = '';

async function data<T>(request: APIRequestContext, path: string): Promise<T> {
  const r = await request.get(`${API}${path}`);
  expect(r.ok(), `GET ${path}: ${r.status()}`).toBe(true);
  return ((await r.json()) as { data: T }).data;
}

async function clockStatus(request: APIRequestContext, run: string): Promise<string> {
  return (await data<{ status: string }>(request, `/runs/${run}/clock`)).status;
}

/** Stops a live run left in a reused data dir (only one paper run may step at a time). */
async function stopLiveRun(request: APIRequestContext): Promise<void> {
  const current = await request.get(`${API}/runs/current/clock`);
  if (!current.ok()) return;
  const st = ((await current.json()) as { data: { status: string } }).data.status;
  if (['created', 'running', 'paused'].includes(st))
    await request.post(`${API}/runs/current/clock`, { data: { action: 'stop' } });
}

/** Plays a run unpaced (speed 0) and waits until the engine says it completed. */
async function playToEnd(request: APIRequestContext, run: string): Promise<void> {
  const r = await request.post(`${API}/runs/${run}/clock`, { data: { action: 'play', speed: 0 } });
  expect(r.status()).toBe(202);
  await expect.poll(() => clockStatus(request, run), { timeout: 60_000, intervals: [500] }).toBe('completed');
  const clock = await data<{ sessions_done: number }>(request, `/runs/${run}/clock`);
  expect(clock.sessions_done).toBe(SESSIONS);
}

/** Steps the clock with the transport button and waits for the virtual clock to move. */
async function stepWithButton(page: Page, name: 'Step one minute' | 'Step to the next scan'): Promise<void> {
  const clock = page.getByTestId('virtual-clock');
  const before = (await clock.textContent()) ?? '';
  await page.getByRole('button', { name }).click();
  await expect(clock).not.toHaveText(before);
}

async function seriousViolations(page: Page): Promise<string[]> {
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

/** The eight screens of the active run, with the heading each one opens on. */
function screens(sym: string): [string, string][] {
  return [
    ['/', 'Desk'],
    ['/plans?day=all', 'Plans'],
    ['/orders', 'Orders'],
    ['/portfolio', 'Portfolio'],
    ['/evaluation', 'Evaluation'],
    [`/symbol/${sym}`, `Symbol ${sym}`],
    ['/lab', 'Lab'],
    ['/settings', 'Settings'],
  ];
}

async function axeEveryScreen(page: Page, theme: (typeof THEMES)[number], sym: string): Promise<void> {
  await page.addInitScript((t) => localStorage.setItem('as.theme', t), theme);
  const found: string[] = [];
  for (const [path, title] of screens(sym)) {
    await page.goto(path);
    await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
    await expect(page.locator('[aria-busy="true"]')).toHaveCount(0, { timeout: 15_000 });
    for (const v of await seriousViolations(page)) found.push(`${path} ${v}`);
  }
  expect(found).toEqual([]);
}

// ─────────────────────────── (a) the default configuration ───────────────────────────

test('(a) a default-configuration run starts, a second one is refused while it can step, and it plays to its end', async ({
  request,
}) => {
  await stopLiveRun(request);
  const created = await request.post(`${API}/runs`, { data: defaultRunBody() });
  expect(created.status()).toBeLessThan(300);
  runA = ((await created.json()) as { data: { config: { id: string } } }).data.config.id;
  expect(runA).toMatch(/^run_/);
  const again = await request.post(`${API}/runs`, { data: defaultRunBody() });
  expect(again.status()).toBe(409);
  expect(await clockStatus(request, runA)).toBe('created');
  await playToEnd(request, runA);
});

test('(a) Desk: the last scan by ticker, the run completed, no EXERCISE mark', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1, name: 'Desk' })).toBeVisible();
  await expect(page.getByTestId('run-id')).toHaveText(`${runA.slice(0, 8)}…`);
  await expect(page.getByTestId('run-ended')).toContainText('COMPLETED');
  await expect(page.getByTestId('exercise-badge')).toHaveCount(0);
  const scan = await data<{ candidates: { ticker: string }[] }>(page.request, `/runs/${runA}/screener`);
  const rows = page.getByRole('table', { name: /Screener/ }).locator('tbody tr');
  if (scan.candidates.length > 0) await expect(rows.first()).toContainText(scan.candidates[0]?.ticker ?? '');
});

test('(a) Plans: real and shadow plans as the server has them; a shadow plan shows reason and resolution, no size or gate', async ({
  page,
}) => {
  const real = await data<unknown[]>(page.request, `/runs/${runA}/plans?limit=500&shadow=exclude`);
  const shadow = await data<{ id: number; ticker: string; shadow_reason: string | null }[]>(
    page.request,
    `/runs/${runA}/plans?limit=500&shadow=only`,
  );
  const scan = await data<{ candidates: { ticker: string }[] }>(page.request, `/runs/${runA}/screener`);
  tickerA = shadow[0]?.ticker ?? scan.candidates[0]?.ticker ?? '';
  expect(tickerA, 'a ticker for the Symbol screen').not.toBe('');
  const table = page.getByRole('table', { name: 'Plans', exact: true });

  await page.goto('/plans?day=all');
  const views = page.getByRole('group', { name: 'Real or shadow plans' });
  await expect(views.getByRole('button', { name: /^Real/ })).toHaveAttribute('aria-pressed', 'true');
  if (real.length === 0) await expect(page.getByText(/^No plans for /)).toBeVisible();
  else await expect(table.locator('tbody tr')).toHaveCount(real.length);

  await views.getByRole('button', { name: /^Shadow/ }).click();
  await expect(page).toHaveURL(/shadow=shadow/);
  if (shadow.length === 0) {
    await expect(page.getByText('No shadow plans for all sessions.')).toBeVisible();
    return;
  }
  await expect(table.locator('tbody tr.as-row-shadow')).toHaveCount(shadow.length);
  const first = table.locator('tbody tr').first();
  await expect(first.getByTestId('shadow-status')).toBeVisible();
  await first.click();
  const trail = page.getByTestId('plan-trail');
  await expect(trail.getByRole('heading', { level: 2, name: /^Shadow plan \d+ ·/ })).toBeVisible();
  await expect(trail.getByTestId('shadow-note')).toContainText('never sized');
  await expect(trail.getByRole('heading', { name: /Shadow resolution/ })).toBeVisible();
  await expect(trail.locator('#trail-size')).toHaveCount(0);
  await expect(trail.locator('#trail-decision')).toHaveCount(0);
  // Tickers, never raw symbol ids.
  await expect(first).toContainText(/Z[A-Z0-9]{2,}/);
});

test('(a) Abstentions: an abstention links to its shadow plan', async ({ page }) => {
  const abst = await data<{ plan: number | null; code: string }[]>(page.request, `/runs/${runA}/abstentions?limit=500`);
  const linked = abst.filter((a) => a.plan !== null);
  if (linked.length === 0) {
    // No setup became a shadow plan (seed 7 after 20 burn-in sessions): no abstention links to one.
    await page.goto('/plans?day=all&tab=abstentions');
    await expect(page.getByRole('heading', { level: 1, name: 'Plans' })).toBeVisible();
    await expect(page.getByTestId('abstention-plan-link')).toHaveCount(0);
    return;
  }
  // Most abstentions are "no setup"; the linked ones carry the shadow reason as their code.
  await page.goto(`/plans?day=all&tab=abstentions&code=${linked[0]?.code}`);
  await page.getByTestId('abstention-plan-link').first().click();
  await expect(page).toHaveURL(/shadow=all/);
  await expect(page.getByTestId('plan-trail').getByTestId('shadow-note')).toBeVisible();
});

test('(a) Evaluation: the synthetic notice without an exercise sentence, burn-in and case sources', async ({
  page,
}) => {
  const info = await data<{ burn_in: { sessions: number; resolved: number } | null }>(page.request, `/runs/${runA}`);
  expect(info.burn_in, 'the run has a burn-in summary').not.toBeNull();
  const meta = await data<{ notice: string; exercise: boolean }>(page.request, '/meta');
  expect(meta.exercise).toBe(false);
  await page.goto('/evaluation');
  await expect(page.getByRole('heading', { level: 1, name: 'Evaluation' })).toBeVisible();
  await expect(page.getByTestId('synthetic-notice')).toContainText(meta.notice);
  await expect(page.getByTestId('exercise-notice')).toHaveCount(0);
  await expect(page.getByTestId('burn-in-summary')).toContainText(
    `Burn-in: ${info.burn_in?.sessions} sessions, ${info.burn_in?.resolved} resolved cases`,
  );
  await expect(page.getByTestId('calibration-sources')).toContainText(/from burn-in/);
  await expect(page.getByTestId('calibration-sources')).toContainText(/from shadow plans/);
});

test('(a) Orders, Portfolio, Symbol, Lab and Settings show the run as the server has it', async ({ page }) => {
  const orders = await data<unknown[]>(page.request, `/runs/${runA}/orders?limit=500`);
  await page.goto('/orders');
  await expect(page.getByRole('heading', { level: 1, name: 'Orders' })).toBeVisible();
  if (orders.length === 0) await expect(page.getByText('No orders yet.')).toBeVisible();
  else await expect(page.getByRole('table', { name: 'Orders' }).locator('tbody tr').first()).toBeVisible();

  await page.goto('/portfolio');
  await expect(page.getByTestId('cash-settled')).toHaveText(/\d/);

  await page.goto(`/symbol/${tickerA}`);
  await expect(page.getByRole('heading', { level: 1, name: `Symbol ${tickerA}` })).toBeVisible();
  await expect(page.getByTestId('symbol-chart')).toBeVisible();

  await page.goto('/lab');
  await expect(page.getByRole('table', { name: 'Runs' }).getByRole('row', { name: new RegExp(runA) })).toBeVisible();

  await page.goto('/settings');
  await expect(page.locator('main')).toContainText(runA);
  await expect(page.locator('main')).toContainText('COMPLETED');
});

for (const theme of THEMES)
  test(`(a) axe: no serious or critical violations on any screen (${theme})`, async ({ page }) => {
    await axeEveryScreen(page, theme, tickerA);
  });

// ─────────────────────────── (b) the exercise preset ───────────────────────────

test('(b) Lab: a new exercise run from the form; the EXERCISE mark sits next to SYNTHETIC', async ({ page }) => {
  const defaults = await data<{ burn_in_sessions: number }>(page.request, '/config/defaults');
  await page.goto('/lab');
  await page.getByRole('button', { name: 'New paper run' }).click();
  const form = page.getByRole('form', { name: 'New paper run' });
  await expect(form.getByTestId('burn-in-input')).toHaveValue(String(defaults.burn_in_sessions));
  // Seed 7 has no setup in its three reported sessions after the default 20 burn-in sessions (WP-47); this run is
  // about orders, fills, the ledger and a funded plan's trail, so it keeps 5 burn-in sessions, as the API trading
  // tests do (docs/plan/contract-changes.md).
  await form.getByTestId('burn-in-input').fill('5');
  await form.getByLabel('Seed').fill(String(SEED));
  await form.getByLabel('Sessions', { exact: true }).fill(String(SESSIONS));
  await form.getByLabel('Universe size').fill(String(UNIVERSE));
  await form.getByTestId('preset-select').selectOption('exercise');
  await expect(form.getByTestId('overrides-diff')).toContainText(/preset/i);
  await form.getByRole('button', { name: 'Create and open Desk' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Desk' })).toBeVisible();
  // The new run is the active one (a data dir reused by `make e2e` also holds older runs).
  const created = await data<{ config: { id: string; strategies: { min_edge_r: number } } }>(
    page.request,
    '/runs/current',
  );
  runB = created.config.id;
  expect(runB).toMatch(/^run_/);
  expect(runB).not.toBe(runA);
  expect(created.config.strategies.min_edge_r).toBeLessThan(0);
  await expect(page.getByTestId('run-id')).toHaveText(`${runB.slice(0, 8)}…`);
  await expect(page.getByTestId('exercise-badge')).toBeVisible();
  await expect(page.getByTestId('exercise-badge')).toContainText('EXERCISE');
  expect(await clockStatus(page.request, runB)).toBe('created');
});

test('(b) Desk: the transport steps to the first scan, the screener fills, a manual order gets its gate decision', async ({
  page,
}) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1, name: 'Desk' })).toBeVisible();
  // A step sent outside the page reaches it on the `clock` channel (nothing here refetches the clock).
  const clock = page.getByTestId('virtual-clock');
  const before = (await clock.textContent()) ?? '';
  await page.waitForTimeout(500); // the socket subscribes after the first render
  const step = await page.request.post(`${API}/runs/${runB}/clock`, { data: { action: 'step', step: 'bucket' } });
  expect(step.status()).toBe(202);
  await expect(clock).not.toHaveText(before);
  // Premarket, the open, then scans until the regular session's first scan (09:45 ET) is on the screener. With a
  // burn-in the screener can already show a scan in premarket, where a manual order is refused as outside the session.
  const rows = page.getByRole('table', { name: /Screener/ }).locator('tbody tr');
  const inSession = async () =>
    ((await data<{ minute_of_session: number | null }>(page.request, `/runs/${runB}/clock`)).minute_of_session ?? -1) >=
    15;
  for (let i = 0; i < 10 && ((await rows.count()) === 0 || !(await inSession())); i++) {
    await stepWithButton(page, 'Step to the next scan');
    await page.waitForTimeout(300);
  }
  await expect(rows.first()).toBeVisible();
  await expect(page.getByTestId('scan-as-of')).toHaveText(/^Scan \d\d:\d\d ET · \d+ symbols$/);
  const scan = await data<{ candidates: { ticker: string; eligible: boolean }[] }>(
    page.request,
    `/runs/${runB}/screener`,
  );
  ticker = scan.candidates.find((c) => c.eligible)?.ticker ?? '';
  expect(ticker).toMatch(/^Z[A-Z0-9]+$/);
  await expect(rows.first()).toContainText(ticker);
  await expect(page.getByTestId('symbol-chart')).toBeVisible();

  const form = page.getByTestId('order-form');
  await form.locator('summary').click();
  await form.getByLabel('Quantity').fill('10');
  await form.getByLabel('Type').selectOption('market');
  const last = Number((await data<{ last: number }>(page.request, `/runs/${runB}/symbols/${ticker}`)).last);
  await form.getByLabel('Stop', { exact: true }).fill((Math.floor(last * 0.97 * 100) / 100).toFixed(2));
  await form.getByRole('button', { name: 'Send paper order' }).click();
  const decision = page.getByTestId('gate-decision');
  await expect(decision).toContainText(`Sent: BUY 10 ${ticker}`);
  await expect(decision).toContainText(/ref mo-\d+/);
  // The gate decides at the next kernel step; the decision (matched by its client_ref) arrives on `decisions`.
  await stepWithButton(page, 'Step one minute');
  await expect(decision).toContainText('APPROVED', { timeout: 15_000 });
  await expect(decision.getByRole('table', { name: /Gate checks/ })).toBeVisible();
});

test('(b) Orders: the protective stop is working and can be cancelled', async ({ page }) => {
  await page.goto('/orders');
  const table = page.getByRole('table', { name: 'Orders' });
  await expect(table.locator('tbody tr').first()).toBeVisible();
  const stop = table.locator('tbody tr', { hasText: 'Stop loss' }).filter({ hasText: ticker }).first();
  await expect(stop).toBeVisible();
  await stop.click();
  const panel = page.getByTestId('order-panel');
  const cancel = panel.getByRole('button', { name: 'Cancel order' });
  await expect(cancel).toBeEnabled();
  await cancel.click();
  await expect(page.locator('output')).toContainText(/Cancel requested for order \d+/);
  await stepWithButton(page, 'Step one minute');
  await expect(stop).toContainText('CANCELLED', { timeout: 15_000 });
});

test('(b) Portfolio: the position shows with live cash, and closes at market', async ({ page }) => {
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

test('(b) kill switch: engaged after confirmation, then re-armed', async ({ page }) => {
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

test('(b) the run plays unpaced to its end; the console shows it completed and stops offering the clock', async ({
  page,
}) => {
  await page.goto('/');
  await playToEnd(page.request, runB);
  await page.reload();
  await expect(page.getByTestId('run-ended')).toContainText('COMPLETED');
  await expect(page.getByTestId('clock-play')).toHaveCount(0);
  await expect(page.getByTestId('kill-switch')).toBeDisabled();
  await expect(page.getByTestId('exercise-badge')).toBeVisible();
});

test('(b) Plans: a funded plan shows its trail with allocation, gate decision, orders and fills', async ({ page }) => {
  const plans = await data<{ id: number; status: string }[]>(page.request, `/runs/${runB}/plans?limit=500`);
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
  const table = page.getByRole('table', { name: 'Plans', exact: true });
  await expect(table.locator('tbody tr').first()).toContainText(/Z[A-Z0-9]{2,}/);
});

test('(b) Orders: orders and their fills', async ({ page }) => {
  const fills = await data<unknown[]>(page.request, `/runs/${runB}/fills?limit=500`);
  expect(fills.length).toBeGreaterThan(0);
  await page.goto('/orders');
  const table = page.getByRole('table', { name: 'Orders' });
  await expect(table.locator('tbody tr', { hasText: 'FILLED' }).first()).toBeVisible();
  await table.locator('tbody tr', { hasText: 'FILLED' }).first().click();
  await expect(page.getByTestId('order-panel')).toContainText(/Fills?/);
  await expect(page.getByTestId('order-panel').getByRole('table').first()).toBeVisible();
});

test('(b) Portfolio: cash, buckets and the cash ledger', async ({ page }) => {
  await page.goto('/portfolio');
  await expect(page.getByTestId('cash-settled')).toHaveText(/\d/);
  await expect(page.getByTestId('cash-unsettled')).toHaveText(/\d/);
  await expect(page.getByTestId('buckets')).toContainText('Afternoon');
  const ledger = page.getByRole('table', { name: 'Cash ledger' });
  await expect(ledger.locator('tbody tr').first()).toBeVisible();
  expect(await ledger.locator('tbody tr').count()).toBeGreaterThan(2);
});

test('(b) Evaluation: trades, equity, daily results, and the server notice with its exercise sentence', async ({
  page,
}) => {
  const summary = await data<{ overall: { trades: number } }>(page.request, `/runs/${runB}/evaluation`);
  expect(summary.overall.trades).toBeGreaterThan(0);
  const meta = await data<{ notice: string; exercise: boolean }>(page.request, '/meta');
  expect(meta.exercise).toBe(true);
  const exerciseSentence = meta.notice.slice(meta.notice.indexOf('Exercise run:'));
  expect(exerciseSentence.startsWith('Exercise run:')).toBe(true);
  await page.goto('/evaluation');
  await expect(page.getByRole('heading', { level: 1, name: 'Evaluation' })).toBeVisible();
  await expect(page.getByTestId('exercise-notice')).toContainText(exerciseSentence);
  await expect(page.getByTestId('synthetic-notice')).toContainText(
    meta.notice.slice(0, meta.notice.indexOf(' Exercise')),
  );
  const tiles = page.locator('[data-testid^="tile-"]');
  await expect(tiles.first()).toBeVisible();
  expect(await tiles.count()).toBeGreaterThanOrEqual(8);
  await expect(page.getByText(/\d+ wins/).first()).toBeVisible();
  await expect(page.getByText(/points · drawdown shaded beneath/)).toBeVisible();
  await page.getByText('Daily results as a table').click();
  await expect(page.getByRole('table', { name: 'Net result per session' }).locator('tbody tr')).toHaveCount(SESSIONS);
  await expect(page.getByTestId('burn-in-summary')).toBeVisible();
});

test('(b) Symbol: chart, panes and features for a real ticker', async ({ page }) => {
  await page.goto(`/symbol/${ticker}`);
  await expect(page.getByRole('heading', { level: 1, name: `Symbol ${ticker}` })).toBeVisible();
  await expect(page.getByTestId('symbol-chart')).toBeVisible();
  await expect(page.getByRole('table', { name: /Daily features/ })).toBeVisible();
});

test('(b) Settings: the run configuration as the engine merged it', async ({ page }) => {
  await page.goto('/settings');
  await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible();
  await expect(page.locator('main')).toContainText(runB);
  await expect(page.locator('main')).toContainText('COMPLETED');
});

for (const theme of THEMES)
  test(`(b) axe: no serious or critical violations on any screen (${theme})`, async ({ page }) => {
    await axeEveryScreen(page, theme, ticker);
  });

test('Lab: an exercise backtest runs with progress and its report carries the exercise notice', async ({ page }) => {
  await page.goto('/lab?tab=backtests');
  const form = page.getByRole('form', { name: 'Start a backtest' });
  await form.getByLabel('First seed').fill('1');
  await form.getByLabel('Seeds', { exact: true }).fill('2');
  await form.getByLabel('Sessions per seed').fill('1');
  await form.getByLabel(/^Label/).fill('e2e backtest');
  await form.getByTestId('backtest-preset').selectOption('exercise');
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
  await expect(page.getByTestId('exercise-notice')).toContainText('Exercise run:');
  await expect(page.getByRole('table', { name: 'Results per seed' }).locator('tbody tr')).toHaveCount(2);
  await expect(page.getByTestId('equity-band')).toBeVisible();
});

test('Lab: compare the two runs, then delete the default one', async ({ page }) => {
  await page.goto('/lab');
  const table = page.getByRole('table', { name: 'Runs' });
  await expect(table.getByRole('row', { name: new RegExp(runB) })).toContainText('EXERCISE');
  await page.getByRole('checkbox', { name: `Compare ${runA}` }).click();
  await page.getByRole('checkbox', { name: `Compare ${runB}` }).click();
  await page.getByRole('button', { name: 'Compare 2/2' }).click();
  await expect(page.getByTestId('compare-table').getByRole('row', { name: /Trades/ })).toBeVisible();
  await page.getByRole('button', { name: '← All runs' }).click();

  await table.getByRole('row', { name: new RegExp(runA) }).click();
  await page.getByRole('button', { name: 'Delete…' }).click();
  const dlg = page.getByRole('dialog', { name: 'Delete this run?' });
  await dlg.getByRole('button', { name: 'Delete run' }).click();
  await expect(dlg).toBeHidden();
  await expect(table).not.toContainText(runA);
  const gone = await page.request.get(`${API}/runs/${runA}`);
  expect(gone.status()).toBe(404);
});
