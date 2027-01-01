import { Navigate, type RouteObject } from 'react-router';
import { Layout } from './Layout';

/** Маршруты админки: каркас с проверкой сессии и по ленивой странице на экран (бандл экрана грузится при открытии). Меню и порядок — `shared/sections.ts`. */
export const routes: RouteObject[] = [
  {
    element: <Layout />,
    children: [
      { path: '/', lazy: async () => ({ Component: (await import('../pages/today')).TodayPage }) },
      { path: '/channel', lazy: async () => ({ Component: (await import('../pages/week')).WeekPage }) },
      { path: '/channel/posts', lazy: async () => ({ Component: (await import('../pages/posts')).PostsPage }) },
      { path: '/channel/rubrics', lazy: async () => ({ Component: (await import('../pages/rubrics')).RubricsPage }) },
      { path: '/channel/memory', lazy: async () => ({ Component: (await import('../pages/memory')).MemoryPage }) },
      { path: '/users', lazy: async () => ({ Component: (await import('../pages/users')).UsersPage }) },
      { path: '/payments', lazy: async () => ({ Component: (await import('../pages/payments')).PaymentsPage }) },
      { path: '/visits', lazy: async () => ({ Component: (await import('../pages/visits')).VisitsPage }) },
      { path: '/awards', lazy: async () => ({ Component: (await import('../pages/awards')).AwardsPage }) },
      { path: '/catalog', lazy: async () => ({ Component: (await import('../pages/catalog')).CatalogPage }) },
      { path: '/catalog/quarantine', lazy: async () => ({ Component: (await import('../pages/quarantine')).QuarantinePage }) },
      { path: '/catalog/franchises', lazy: async () => ({ Component: (await import('../pages/franchises')).FranchisesPage }) },
      { path: '/tags', lazy: async () => ({ Component: (await import('../pages/tags')).TagsPage }) },
      { path: '/opinions', lazy: async () => ({ Component: (await import('../pages/opinions')).OpinionsPage }) },
      { path: '/models', lazy: async () => ({ Component: (await import('../pages/models')).ModelsPage }) },
      { path: '/models/connections', lazy: async () => ({ Component: (await import('../pages/connections')).ConnectionsPage }) },
      { path: '/models/frames', lazy: async () => ({ Component: (await import('../pages/frames')).FramesPage }) },
      { path: '/arena', lazy: async () => ({ Component: (await import('../pages/arena')).ArenaPage }) },
      { path: '/recs', lazy: async () => ({ Component: (await import('../pages/recs')).RecsPage }) },
      { path: '/features', lazy: async () => ({ Component: (await import('../pages/features')).FeaturesPage }) },
      { path: '/look', lazy: async () => ({ Component: (await import('../pages/look')).LookPage }) },
      { path: '/access', lazy: async () => ({ Component: (await import('../pages/access')).AccessPage }) },
      { path: '/system', lazy: async () => ({ Component: (await import('../pages/system')).SystemPage }) },
      // прежний адрес «Редакции»: на него могли остаться закладки
      { path: '/editorial', element: <Navigate to="/channel" replace /> },
      { path: '*', element: <Navigate to="/" replace /> },
    ],
  },
];
