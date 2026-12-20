import { defineConfig, devices } from '@playwright/test';

/**
 * End-to-end tests against `npm run dev:fixtures` on 127.0.0.1 (never file://). `AS_E2E_PORT` (or `E2E_PORT`)
 * overrides the port so parallel worktrees do not collide.
 */
const PORT = Number(process.env.AS_E2E_PORT || process.env.E2E_PORT) || 5199;

export default defineConfig({
  testDir: 'e2e',
  timeout: 60_000,
  fullyParallel: false,
  workers: 1,
  reporter: [['list']],
  use: { baseURL: `http://127.0.0.1:${PORT}`, trace: 'retain-on-failure', viewport: { width: 1440, height: 900 } },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } } }],
  webServer: {
    command: `npx vite --mode fixtures --port ${PORT} --strictPort`,
    url: `http://127.0.0.1:${PORT}/api/v1/health`,
    reuseExistingServer: false,
    timeout: 60_000,
  },
});
