import { mkdirSync } from 'node:fs';
import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';

const SHOTS = process.env.AS_SCREENSHOTS ?? '../../../reports/wp-01-screens';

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

test.beforeEach(async ({ page }) => {
  await reset(page);
});

test('shell renders the global bar, rail, screen and footer', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1, name: 'Desk' })).toBeVisible();
  await expect(page.getByText('SYNTHETIC · PAPER')).toBeVisible();
  await expect(page.getByTestId('run-id')).toHaveText(/^run_7k2m…$/);
  await expect(page.getByTestId('virtual-clock')).toHaveText(/^Tue 14 Jan 10:\d\d:00 ET$/);
  await expect(page.getByTestId('bucket-chip')).toContainText('Open');
  await expect(page.getByTestId('disclaimer')).toHaveText('Synthetic market · research only · not financial advice');
  await expect(page.getByRole('navigation', { name: 'Screens' }).getByRole('link')).toHaveCount(7);
  await expect(page.getByRole('link', { name: /Desk/ })).toHaveAttribute('aria-current', 'page');
});

test('every screen is reachable by keyboard shortcut', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1, name: 'Desk' })).toBeVisible();
  const go: [string, string, string][] = [
    ['p', '/plans', 'Plans'],
    ['f', '/portfolio', 'Portfolio'],
    ['o', '/orders', 'Orders'],
    ['e', '/evaluation', 'Evaluation'],
    ['l', '/lab', 'Lab'],
    ['s', '/settings', 'Settings'],
    ['d', '/', 'Desk'],
  ];
  for (const [key, path, title] of go) {
    await page.keyboard.press('g');
    await page.keyboard.press(key);
    await expect(page).toHaveURL(new RegExp(`${path === '/' ? '/$' : `${path}$`}`));
    await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible();
  }
  // The symbol screen through the command menu (⌘K / Ctrl K).
  await page.keyboard.press('ControlOrMeta+k');
  const box = page.getByRole('combobox', { name: /Type a screen/ });
  await expect(box).toBeFocused();
  await box.fill('ZMKT');
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/\/symbol\/ZMKT$/);
  await expect(page.getByRole('heading', { level: 1, name: 'Symbol ZMKT' })).toBeVisible();
  // Help sheet.
  await page.keyboard.press('Shift+?');
  await expect(page.getByRole('dialog', { name: 'Keyboard shortcuts' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog', { name: 'Keyboard shortcuts' })).toBeHidden();
});

test('transport controls change the clock', async ({ page }) => {
  await page.goto('/');
  const clock = page.getByTestId('virtual-clock');
  await expect(clock).toHaveText(/ET$/);
  const before = await clock.textContent();
  await page.getByTestId('clock-step').click();
  await expect(clock).not.toHaveText(before ?? '');
  const minute = (t: string | null) => Number(/(\d\d):(\d\d):00/.exec(t ?? '')?.[2]);
  expect((minute(await clock.textContent()) - minute(before) + 60) % 60).toBe(1);
  // Keyboard step and speed.
  await page.locator('main').click();
  await page.keyboard.press('.');
  await expect.poll(async () => (minute(await clock.textContent()) - minute(before) + 60) % 60).toBe(2);
  await page.keyboard.press('4');
  await expect(page.getByTestId('clock-speed')).toHaveValue('300');
  // Play advances the clock by itself, pause stops it.
  await page.getByRole('button', { name: 'Play' }).click();
  await expect(page.getByRole('button', { name: 'Pause' })).toBeVisible();
  const playing = await clock.textContent();
  await expect(clock).not.toHaveText(playing ?? '', { timeout: 5000 });
  await page.getByRole('button', { name: 'Pause' }).click();
  await expect(page.getByRole('button', { name: 'Play' })).toBeVisible();
  await expect(page.getByRole('status').or(page.locator('output'))).toContainText(/Clock paused/);
});

test('kill switch asks for confirmation', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('kill-switch').click();
  const dlg = page.getByRole('dialog', { name: 'Engage the kill switch?' });
  await expect(dlg).toBeVisible();
  await dlg.getByRole('button', { name: 'Cancel' }).click();
  await expect(dlg).toBeHidden();
  await expect(page.getByTestId('kill-switch')).toBeFocused();
});

test('theme toggle switches and persists', async ({ page }) => {
  await page.goto('/');
  const html = page.locator('html');
  const first = await html.getAttribute('data-theme');
  await page.getByTestId('theme-toggle').click();
  const second = first === 'dark' ? 'light' : 'dark';
  await expect(html).toHaveAttribute('data-theme', second);
  await page.reload();
  await expect(html).toHaveAttribute('data-theme', second);
});

for (const theme of ['dark', 'light'] as const) {
  test(`no serious or critical axe violations (${theme})`, async ({ page }) => {
    await setTheme(page, theme);
    await page.goto('/');
    await expect(page.getByRole('heading', { level: 1, name: 'Desk' })).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
    expect(await seriousViolations(page)).toEqual([]);
    await page.goto('/dev/kit');
    await expect(page.getByRole('heading', { level: 1, name: 'Kit gallery' })).toBeVisible();
    await expect(page.getByRole('table', { name: 'Screener (fixture)' })).toBeVisible();
    expect(await seriousViolations(page)).toEqual([]);
    for (const state of ['empty', 'loading', 'error', 'long']) {
      await page.goto(`/dev/kit?state=${state}`);
      await expect(page.getByRole('heading', { level: 1, name: 'Kit gallery' })).toBeVisible();
      expect(await seriousViolations(page), state).toEqual([]);
    }
  });
}

for (const width of [1024, 1280, 1920]) {
  test(`no sideways scroll at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    for (const path of ['/', '/plans', '/dev/kit', '/dev/kit?state=long']) {
      await page.goto(path);
      await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
      await page.waitForTimeout(150);
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
      );
      expect(overflow, `${path} at ${width}`).toBeLessThanOrEqual(0);
    }
  });
}

test('screenshots for review', async ({ page }) => {
  mkdirSync(SHOTS, { recursive: true });
  await setTheme(page, 'dark');
  await page.goto('/');
  await expect(page.getByTestId('virtual-clock')).toHaveText(/ET$/);
  await page.screenshot({ path: `${SHOTS}/shell-dark.png` });
  await page.setViewportSize({ width: 1440, height: 3200 });
  await page.goto('/dev/kit');
  await expect(page.getByRole('table', { name: 'Screener (fixture)' })).toBeVisible();
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/kit-dark.png` });
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.evaluate(() => localStorage.setItem('as.theme', 'light'));
  await page.addInitScript(() => localStorage.setItem('as.theme', 'light'));
  await page.goto('/');
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  await page.screenshot({ path: `${SHOTS}/shell-light.png` });
  await page.setViewportSize({ width: 1440, height: 3200 });
  await page.goto('/dev/kit');
  await expect(page.getByRole('table', { name: 'Screener (fixture)' })).toBeVisible();
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/kit-light.png` });
});
