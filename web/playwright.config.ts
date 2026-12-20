import { mkdirSync } from 'node:fs';
import { createServer } from 'node:net';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig, devices, type PlaywrightTestConfig } from '@playwright/test';

/**
 * Two Playwright projects, always on 127.0.0.1 (never file://):
 *
 * - `fixtures`: the console against `vite --mode fixtures` (the in-process fixture engine). `AS_E2E_PORT` (or
 *   `E2E_PORT` outside `make e2e`) sets its port so parallel worktrees do not collide. `npm run e2e`.
 * - `real`: the console against the real `artha` binary (`e2e/real/`). Two ways to get the binary:
 *   - `make e2e` starts it (console embedded, fresh build) and passes `ARTHA_BASE_URL`; the tests use it directly.
 *   - `npm run e2e:real` starts it here: `ARTHA_BIN` (default `$CARGO_TARGET_DIR/release/artha`, else
 *     `../target/release/artha`) on a free loopback port with a fresh data dir (`ARTHA_E2E_DATA_DIR`, default
 *     `$CARGO_TARGET_DIR/e2e-data/<time>`), run from the repository root so the default `./config` is found, plus a
 *     Vite dev server on another free port that proxies `/api` and `/ws` to it (so the console under test is the
 *     source in this tree, not whatever was embedded at the last cargo build).
 *
 * `AS_E2E_TARGET` = `fixtures` | `real` | `all` picks the projects (and the servers started). Default: `all` when
 * `ARTHA_BASE_URL` is set (that is `make e2e`), else `fixtures`.
 */
const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, '..');
const base = process.env.ARTHA_BASE_URL?.replace(/\/$/, '');
const target = process.env.AS_E2E_TARGET ?? (base ? 'all' : 'fixtures');
const withFixtures = target === 'fixtures' || target === 'all';
const withReal = target === 'real' || target === 'all';

/** A free loopback port (asked once; the value is kept in the environment so worker processes agree). */
async function freePort(envName: string): Promise<number> {
  const known = Number(process.env[envName]);
  if (known) return known;
  const port = await new Promise<number>((ok, fail) => {
    const srv = createServer();
    srv.once('error', fail);
    srv.listen(0, '127.0.0.1', () => {
      const a = srv.address();
      srv.close(() => (typeof a === 'object' && a ? ok(a.port) : fail(new Error('no port'))));
    });
  });
  process.env[envName] = String(port);
  return port;
}

// Under `make e2e`, E2E_PORT is the binary's port, so the fixture server must not take it.
const FIXTURE_PORT = Number(process.env.AS_E2E_PORT || (base ? '' : process.env.E2E_PORT)) || 5199;
const desktop = { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } };

const projects: NonNullable<PlaywrightTestConfig['projects']> = [];
const webServer: Extract<NonNullable<PlaywrightTestConfig['webServer']>, unknown[]> = [];

if (withFixtures) {
  projects.push({
    name: 'fixtures',
    testDir: 'e2e',
    testIgnore: 'real/**',
    use: { ...desktop, baseURL: `http://127.0.0.1:${FIXTURE_PORT}` },
  });
  webServer.push({
    command: `npx vite --mode fixtures --port ${FIXTURE_PORT} --strictPort`,
    url: `http://127.0.0.1:${FIXTURE_PORT}/api/v1/health`,
    reuseExistingServer: false,
    timeout: 60_000,
  });
}

if (withReal) {
  let realBase = base;
  if (!realBase) {
    const apiPort = await freePort('AS_E2E_API_PORT');
    const webPort = await freePort('AS_E2E_WEB_PORT');
    const cargoTarget = process.env.CARGO_TARGET_DIR || resolve(repo, 'target');
    const bin = process.env.ARTHA_BIN || resolve(cargoTarget, 'release/artha');
    process.env.ARTHA_E2E_DATA_DIR ||= resolve(cargoTarget, 'e2e-data', new Date().toISOString().replace(/[:.]/g, '-'));
    const data = process.env.ARTHA_E2E_DATA_DIR;
    mkdirSync(data, { recursive: true });
    webServer.push({
      command: `"${bin}" --data-dir "${data}" serve --bind 127.0.0.1:${apiPort}`,
      cwd: repo,
      url: `http://127.0.0.1:${apiPort}/api/v1/health`,
      reuseExistingServer: false,
      timeout: 30_000,
    });
    webServer.push({
      command: `npx vite --port ${webPort} --strictPort`,
      env: { ARTHA_API: `127.0.0.1:${apiPort}` },
      url: `http://127.0.0.1:${webPort}/api/v1/health`,
      reuseExistingServer: false,
      timeout: 60_000,
    });
    realBase = `http://127.0.0.1:${webPort}`;
  }
  projects.push({
    name: 'real',
    testDir: 'e2e/real',
    // The file shares one run, in order; the whole project should finish in about three minutes.
    timeout: 90_000,
    use: { ...desktop, baseURL: realBase },
  });
}

export default defineConfig({
  timeout: 60_000,
  fullyParallel: false,
  workers: 1,
  reporter: [['list']],
  use: { trace: 'retain-on-failure', viewport: { width: 1440, height: 900 } },
  projects,
  webServer,
});
