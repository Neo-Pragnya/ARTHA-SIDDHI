import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';
import { fixtureServer } from './fixtures/server/plugin.ts';

/**
 * `npm run dev` proxies `/api` and `/ws` to the Rust binary on 127.0.0.1:8787 (`ARTHA_API` overrides the address,
 * e.g. `ARTHA_API=127.0.0.1:8791`); `npm run dev:fixtures` (`--mode fixtures`) serves both from the in-process
 * fixture server instead.
 */
export default defineConfig(({ mode }) => {
  const fixtures = mode === 'fixtures';
  const api = process.env.ARTHA_API || '127.0.0.1:8787';
  return {
    plugins: [react(), tailwindcss(), ...(fixtures ? [fixtureServer()] : [])],
    server: {
      host: '127.0.0.1',
      port: 5173,
      proxy: fixtures
        ? undefined
        : {
            '/api': { target: `http://${api}`, changeOrigin: false },
            '/ws': { target: `ws://${api}`, ws: true },
          },
    },
    preview: { host: '127.0.0.1', port: 4173 },
    build: { target: 'es2022', sourcemap: true, chunkSizeWarningLimit: 600 },
  };
});
