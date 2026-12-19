/**
 * Entry: router (every screen a lazy chunk), query client, live layer binding, theme. Routes are complete and
 * stable: screen packages replace the page module in their own `pages/<name>/` folder, never this file.
 */
import { QueryClientProvider } from '@tanstack/react-query';
import { type ComponentType, StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { createBrowserRouter, type RouteObject, RouterProvider } from 'react-router';
import './index.css';
import { createQueryClient } from './lib/api.ts';
import { bindQueryClient } from './lib/live.ts';
import './lib/theme.ts';
import { ErrorBox } from './ui/kit.tsx';
import { Layout } from './ui/shell/Layout.tsx';

type PageModule = { default: ComponentType };
const page = (load: () => Promise<PageModule>): Pick<RouteObject, 'lazy'> => ({
  lazy: async () => ({ Component: (await load()).default }),
});

function RouteError() {
  return (
    <div className="p-4">
      <ErrorBox
        title="This screen failed to load."
        error={new Error('Reload the page to try again.')}
        onRetry={() => location.reload()}
      />
    </div>
  );
}

export const routes: RouteObject[] = [
  {
    path: '/',
    element: <Layout />,
    errorElement: <RouteError />,
    children: [
      { index: true, ...page(() => import('./pages/desk/index.tsx')) },
      { path: 'symbol/:ticker', ...page(() => import('./pages/symbol/index.tsx')) },
      { path: 'plans', ...page(() => import('./pages/plans/index.tsx')) },
      { path: 'portfolio', ...page(() => import('./pages/portfolio/index.tsx')) },
      { path: 'orders', ...page(() => import('./pages/orders/index.tsx')) },
      { path: 'evaluation', ...page(() => import('./pages/evaluation/index.tsx')) },
      { path: 'lab', ...page(() => import('./pages/lab/index.tsx')) },
      { path: 'settings', ...page(() => import('./pages/settings/index.tsx')) },
      { path: 'dev/kit', ...page(() => import('./pages/dev/index.tsx')) },
      { path: '*', ...page(() => import('./pages/dev/not-found.tsx')) },
    ],
  },
];

const queryClient = createQueryClient();
bindQueryClient(queryClient);
const router = createBrowserRouter(routes);

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  </StrictMode>,
);
