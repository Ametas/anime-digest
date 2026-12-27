import { Navigate, type RouteObject } from 'react-router';
import { Layout } from './Layout';

/** Маршруты админки: каркас с проверкой сессии и по ленивой странице на раздел (бандл раздела грузится при открытии). */
export const routes: RouteObject[] = [
  {
    element: <Layout />,
    children: [
      { path: '/', lazy: async () => ({ Component: (await import('../pages/overview')).OverviewPage }) },
      { path: '/visits', lazy: async () => ({ Component: (await import('../pages/visits')).VisitsPage }) },
      { path: '/payments', lazy: async () => ({ Component: (await import('../pages/payments')).PaymentsPage }) },
      { path: '/users', lazy: async () => ({ Component: (await import('../pages/users')).UsersPage }) },
      { path: '/catalog', lazy: async () => ({ Component: (await import('../pages/catalog')).CatalogPage }) },
      { path: '/system', lazy: async () => ({ Component: (await import('../pages/system')).SystemPage }) },
      { path: '/models', lazy: async () => ({ Component: (await import('../pages/models')).ModelsPage }) },
      { path: '/models/frames', lazy: async () => ({ Component: (await import('../pages/frames')).FramesPage }) },
      { path: '/arena', lazy: async () => ({ Component: (await import('../pages/arena')).ArenaPage }) },
      { path: '/tags', lazy: async () => ({ Component: (await import('../pages/tags')).TagsPage }) },
      { path: '/recs', lazy: async () => ({ Component: (await import('../pages/recs')).RecsPage }) },
      { path: '/awards', lazy: async () => ({ Component: (await import('../pages/awards')).AwardsPage }) },
      { path: '/editorial', lazy: async () => ({ Component: (await import('../pages/editorial')).EditorialPage }) },
      { path: '/look', lazy: async () => ({ Component: (await import('../pages/look')).LookPage }) },
      { path: '/access', lazy: async () => ({ Component: (await import('../pages/access')).AccessPage }) },
      { path: '*', element: <Navigate to="/" replace /> },
    ],
  },
];
