import { expect, test } from '@playwright/test';
import { noSidewaysScroll, reset, seriousViolations, setTheme, shoot } from './wp22-helpers.ts';

test.beforeEach(async ({ page }) => {
  await reset(page);
});

test('policy: config hash, versions, buckets and limits against the defaults', async ({ page }) => {
  await page.goto('/settings');
  await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible();
  await expect(page.getByTestId('config-hash')).toHaveText(/^[0-9a-f]{64}$/);
  await expect(page.getByText('policy v1 · exec v1')).toBeVisible();
  await expect(page.getByRole('table', { name: 'Buckets' }).locator('tbody tr')).toHaveCount(8);
  await expect(page.getByRole('table', { name: 'Policy limits' })).toContainText('0.50%');
  // A stored run with overrides shows what changed.
  await page.goto('/settings?run=run_q9w2e7r5t1y6');
  await expect(page.getByRole('table', { name: 'Policy limits' })).toContainText('changed from 0.50%');
});

test('strategy switch is a command; keyboard reaches tabs and switches', async ({ page }) => {
  await page.goto('/settings');
  await page.getByRole('tab', { name: 'Policy' }).focus();
  await page.keyboard.press('ArrowRight');
  await expect(page).toHaveURL(/tab=strategies/);
  const sw = page.getByRole('switch', { name: 'range_revert_long enabled' });
  await expect(sw).toHaveAttribute('aria-checked', 'false');
  await sw.focus();
  await page.keyboard.press('Enter');
  await expect(sw).toHaveAttribute('aria-checked', 'true');
  await expect(page.locator('output')).toContainText(/range_revert_long enabled; applies after \d\d:\d\d ET/);
  await page.reload();
  await expect(page.getByRole('switch', { name: 'range_revert_long enabled' })).toHaveAttribute('aria-checked', 'true');
});

test('stored run: switches are read-only', async ({ page }) => {
  await page.goto('/settings?run=run_p4c8e2a7b1d3&tab=strategies');
  await expect(page.getByText('Viewing a stored run: switches are read-only.')).toBeVisible();
  await expect(page.getByRole('switch', { name: 'orb_long enabled' })).toBeDisabled();
});

test('appearance changes theme and density; shortcuts are listed', async ({ page }) => {
  await setTheme(page, 'dark');
  await page.goto('/settings?tab=appearance');
  await page.getByRole('radio', { name: /Light/ }).check();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  await page.getByRole('radio', { name: /Comfortable/ }).check();
  await expect(page.locator('html')).toHaveAttribute('data-density', 'comfortable');
  await page.getByRole('radio', { name: /Compact/ }).check();
  await page.goto('/settings?tab=shortcuts');
  await expect(page.getByText('Go to Settings')).toBeVisible();
});

test('empty (no run) and error fixtures', async ({ page }) => {
  await page.goto('/settings?fixture=norun');
  await expect(page.getByText('No active run — start one in Lab.')).toBeVisible();
  await page.goto('/settings?fixture=norun&tab=appearance');
  await expect(page.getByRole('radio', { name: /Light/ })).toBeVisible();
  await page.goto('/settings?fixture=error');
  await expect(page.getByRole('alert').first()).toContainText(/Request req_/);
  await page.goto('/settings?fixture=empty&tab=strategies');
  await expect(page.getByRole('switch').first()).toBeVisible();
});

for (const theme of ['dark', 'light'] as const) {
  test(`axe has no serious or critical violations (${theme})`, async ({ page }) => {
    await setTheme(page, theme);
    for (const path of [
      '/settings',
      '/settings?tab=strategies',
      '/settings?tab=models',
      '/settings?tab=appearance',
      '/settings?tab=shortcuts',
      '/settings?run=run_q9w2e7r5t1y6&tab=strategies',
      '/settings?fixture=norun',
      '/settings?fixture=error',
    ]) {
      await page.goto(path);
      await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible();
      await page.waitForTimeout(300);
      expect(await seriousViolations(page), path).toEqual([]);
    }
  });
}

for (const width of [1280, 1920]) {
  test(`no sideways scroll at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    for (const path of ['/settings', '/settings?tab=strategies', '/settings?tab=models', '/settings?tab=shortcuts']) {
      await page.goto(path);
      await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
      await noSidewaysScroll(page, `${path} at ${width}`);
    }
  });
}

test('screenshots for review', async ({ page }) => {
  for (const theme of ['dark', 'light'] as const) {
    await page.addInitScript((t) => localStorage.setItem('as.theme', t), theme);
    for (const [path, name] of [
      ['/settings', 'settings-policy'],
      ['/settings?tab=strategies', 'settings-strategies'],
      ['/settings?tab=models', 'settings-models'],
      ['/settings?tab=appearance', 'settings-appearance'],
    ] as const) {
      await page.goto(path);
      await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible();
      await shoot(page, `${name}-${theme}`);
    }
  }
});
