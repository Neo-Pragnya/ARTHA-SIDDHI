import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';
import { fixtureServer } from './fixtures/server/plugin.ts';

/**
 * `npm run dev` proxies `/api` and `/ws` to the Rust binary on 127.0.0.1:8787; `npm run dev:fixtures`
 * (`--mode fixtures`) serves both from the in-process fixture server instead.
 */
export default defineConfig(({ mode }) => {
  const fixtures = mode === 'fixtures';
  return {
    plugins: [react(), tailwindcss(), ...(fixtures ? [fixtureServer()] : [])],
    server: {
      host: '127.0.0.1',
      port: 5173,
      proxy: fixtures
        ? undefined
        : {
            '/api': { target: 'http://127.0.0.1:8787', changeOrigin: false },
            '/ws': { target: 'ws://127.0.0.1:8787', ws: true },
          },
    },
    preview: { host: '127.0.0.1', port: 4173 },
    build: { target: 'es2022', sourcemap: true, chunkSizeWarningLimit: 600 },
  };
});
