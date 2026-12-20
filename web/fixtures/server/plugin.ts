/**
 * Vite plugin serving the fixture back end (enabled by `npm run dev:fixtures`, i.e. `vite --mode fixtures`):
 * the REST surface at `/api/v1` from `routes.ts` and a WebSocket at `/ws` from `hub.ts`, both over one scripted
 * `FixtureSession`. The virtual clock advances on a 100 ms wall tick while playing.
 *
 * Variants: header `x-fixture: empty|norun|error|slow` (the console forwards `?fixture=` from its URL) or
 * `?fixture=` on the API URL. `POST /api/v1/__fixture/reset` restarts the session (end-to-end tests).
 */

import type { IncomingMessage, ServerResponse } from 'node:http';
import type { Plugin, ViteDevServer } from 'vite';
import { WebSocketServer } from 'ws';
import { resetCases } from '../cases.ts';
import { Hub, type HubClient } from '../hub.ts';
import { route, type Variant } from '../routes.ts';
import { FixtureSession } from '../session.ts';

const VARIANTS = new Set<Variant>(['typical', 'empty', 'norun', 'error', 'slow']);
const TICK_MS = 100;
const MAX_MINUTES_PER_TICK = 30;

function readBody(req: IncomingMessage): Promise<unknown> {
  return new Promise((resolve) => {
    let raw = '';
    req.on('data', (c: Buffer) => {
      raw += c.toString('utf8');
    });
    req.on('end', () => {
      try {
        resolve(raw ? JSON.parse(raw) : undefined);
      } catch {
        resolve(Symbol.for('bad-json'));
      }
    });
  });
}

export function fixtureServer(opts: { seed?: number } = {}): Plugin {
  let session = new FixtureSession(opts.seed ?? 7);
  let hub = new Hub(session);
  let acc = 0;
  let timer: ReturnType<typeof setInterval> | null = null;
  let beat: ReturnType<typeof setInterval> | null = null;

  const tick = () => {
    if (!session.paused) {
      acc += session.speed === 0 ? MAX_MINUTES_PER_TICK * 60_000 : TICK_MS * session.speed;
      const minutes = Math.min(MAX_MINUTES_PER_TICK, Math.floor(acc / 60_000));
      acc -= minutes * 60_000;
      if (minutes > 0) session.run(minutes);
    }
    hub.publish(session.drain());
  };

  const reset = () => {
    resetCases();
    const clients = hub.clients;
    session = new FixtureSession(opts.seed ?? 7);
    hub = new Hub(session);
    for (const c of clients) {
      c.subs.clear();
      hub.clients.add(c);
    }
    acc = 0;
  };

  return {
    name: 'artha-fixture-server',
    apply: 'serve',
    configureServer(server: ViteDevServer) {
      server.middlewares.use('/api/v1', async (req: IncomingMessage, res: ServerResponse) => {
        const url = new URL(req.url ?? '/', 'http://fixture');
        const header = String(req.headers['x-fixture'] ?? url.searchParams.get('fixture') ?? 'typical') as Variant;
        const variant: Variant = VARIANTS.has(header) ? header : 'typical';
        const method = (req.method ?? 'GET').toUpperCase();
        const body = method === 'POST' ? await readBody(req) : undefined;
        res.setHeader('content-type', 'application/json; charset=utf-8');
        if (url.pathname === '/__fixture/reset' && method === 'POST') {
          reset();
          res.statusCode = 200;
          res.end(JSON.stringify({ ok: true }));
          return;
        }
        if (body === Symbol.for('bad-json')) {
          res.statusCode = 400;
          res.end(
            JSON.stringify({
              error: { code: 'bad_request', message: 'Body is not JSON.', request_id: 'req_badjson0' },
            }),
          );
          return;
        }
        if (variant === 'slow') await new Promise((r) => setTimeout(r, 1500));
        const out = route(session, { method, path: url.pathname, query: url.searchParams, body, variant });
        res.statusCode = out.status;
        res.end(JSON.stringify(out.body));
        if (out.changed) {
          hub.publish(session.drain());
          hub.touch('clock');
          hub.touch('portfolio');
        }
      });

      const wss = new WebSocketServer({ noServer: true });
      server.httpServer?.on('upgrade', (req, socket, head) => {
        if (new URL(req.url ?? '/', 'http://fixture').pathname !== '/ws') return;
        wss.handleUpgrade(req, socket, head, (ws) => {
          const client: HubClient = { send: (t) => ws.readyState === ws.OPEN && ws.send(t), subs: new Set() };
          hub.clients.add(client);
          ws.on('message', (data) => hub.receive(client, String(data)));
          ws.on('close', () => hub.clients.delete(client));
        });
      });

      timer = setInterval(tick, TICK_MS);
      beat = setInterval(() => hub.heartbeat(), 15_000);
      server.httpServer?.on('close', () => {
        if (timer) clearInterval(timer);
        if (beat) clearInterval(beat);
        wss.close();
      });
    },
  };
}
