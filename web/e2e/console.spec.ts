import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';

/** The console as one product: every screen in its shell, and the inspector drawer below 1280 px. */

const SCREENS: [string, string][] = [
  ['/', 'Desk'],
  ['/symbol/ZBBC', 'Symbol ZBBC'],
  ['/plans', 'Plans'],
  ['/portfolio', 'Portfolio'],
  ['/orders', 'Orders'],
  ['/evaluation', 'Evaluation'],
  ['/lab', 'Lab'],
  ['/settings', 'Settings'],
];

const sideways = (page: Page) =>
  page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);

test.beforeEach(async ({ page }) => {
  await page.request.post('/api/v1/__fixture/reset');
});

test('every screen has its page, the rail, the footer notice and no placeholder', async ({ page }) => {
  for (const [path, title] of SCREENS) {
    await page.goto(path);
    await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible();
    await expect(page.getByRole('navigation', { name: 'Screens' }).getByRole('link')).toHaveCount(7);
    await expect(page.getByTestId('disclaimer')).toHaveText('Synthetic market · research only · not financial advice');
    await expect(page.getByText(/is built by WP-|placeholder/i)).toHaveCount(0);
  }
});

for (const width of [1024, 1440]) {
  test(`no sideways scroll on any screen at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 });
    for (const [path, title] of SCREENS) {
      await page.goto(path);
      await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible();
      expect(await sideways(page), path).toBeLessThanOrEqual(0);
    }
  });
}

test.describe('inspector at 1024px', () => {
  test.use({ viewport: { width: 1024, height: 768 } });

  test('Plans: selecting a row opens the drawer; Escape closes it and focus stays on the row', async ({ page }) => {
    await page.goto('/plans');
    const drawer = page.getByRole('complementary', { name: 'Plan trail' });
    await expect(drawer).toBeHidden();
    const row = page.getByRole('row').nth(3);
    await row.click();
    await expect(drawer).toBeVisible();
    await expect(drawer.getByRole('heading', { level: 2 })).toContainText(/Plan \d+/);
    expect(await sideways(page)).toBeLessThanOrEqual(0);
    await page.keyboard.press('Escape');
    await expect(drawer).toBeHidden();
    await expect(page.locator('tr:focus')).toHaveAttribute('aria-selected', 'true');
  });

  test('Orders: Enter opens the drawer and moves focus to the order heading', async ({ page }) => {
    await page.goto('/orders');
    await page.getByRole('row').nth(2).click();
    const drawer = page.getByRole('complementary', { name: 'Order detail' });
    await drawer.getByRole('button', { name: /^Close / }).click();
    await expect(drawer).toBeHidden();
    await page.keyboard.press('Enter');
    await expect(drawer).toBeVisible();
    await expect(drawer.getByRole('heading', { level: 2 })).toBeFocused();
  });

  test('Desk: the inspector opens from its button and closes back to it', async ({ page }) => {
    await page.goto('/');
    const open = page.getByRole('button', { name: 'Show inspector' });
    await open.click();
    const drawer = page.getByRole('complementary', { name: /^Inspector for / });
    await expect(drawer).toBeVisible();
    await expect(drawer.getByTestId('inspector-regime')).toBeVisible();
    await drawer.getByRole('button', { name: /^Close / }).click();
    await expect(drawer).toBeHidden();
    await expect(open).toBeFocused();
  });

  for (const theme of ['dark', 'light'] as const) {
    test(`open drawers have no serious or critical axe violations (${theme})`, async ({ page }) => {
      await page.addInitScript((t) => localStorage.setItem('as.theme', t), theme);
      for (const path of ['/plans', '/orders']) {
        await page.goto(path);
        await page.getByRole('row').nth(2).click();
        await expect(page.getByTestId('inspector')).toHaveAttribute('data-drawer', 'open');
        const r = await new AxeBuilder({ page }).include('[data-testid=inspector]').analyze();
        const bad = r.violations.filter((v) => v.impact === 'serious' || v.impact === 'critical').map((v) => v.id);
        expect(bad, path).toEqual([]);
      }
    });
  }
});

test('at 1440px the inspector is docked and has no Close button', async ({ page }) => {
  await page.goto('/plans');
  const panel = page.getByRole('complementary', { name: 'Plan trail' });
  await expect(panel).toBeVisible();
  await expect(panel.getByRole('button', { name: /^Close / })).toBeHidden();
  await expect(page.getByRole('button', { name: /Show trail/ })).toHaveCount(0);
});

test('without an active run every run-scoped screen says so the same way', async ({ page }) => {
  for (const [path, title] of SCREENS.filter(([p]) => p !== '/lab')) {
    await page.goto(`${path}?fixture=norun`);
    await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible();
    await expect(page.getByText('No active run — start one in Lab.')).toBeVisible();
    await expect(page.getByRole('link', { name: 'Open Lab' })).toBeVisible();
  }
});

test('filter counts stay blank while the list has failed to load', async ({ page }) => {
  await page.goto('/orders?fixture=error');
  await expect(page.getByText('Could not load this.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'All', exact: true })).toBeVisible();
});
