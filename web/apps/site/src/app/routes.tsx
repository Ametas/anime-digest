import { Navigate, type RouteObject } from 'react-router';
import { Layout } from './Layout';

/** Маршруты сайта. Экраны грузятся лениво: у каждого свой чанк. */
export const routes: RouteObject[] = [
  {
    // Всё внутри — только по сессии (SessionGate); страница входа — отдельный HTML, не маршрут.
    Component: Layout,
    children: [
      { path: '/', lazy: async () => ({ Component: (await import('../pages/home')).HomePage }) },
      { path: '/diary', lazy: async () => ({ Component: (await import('../pages/diary')).DiaryPage }) },
      { path: '/schedule', lazy: async () => ({ Component: (await import('../pages/schedule')).SchedulePage }) },
      { path: '/recommendations', lazy: async () => ({ Component: (await import('../pages/recommendations')).RecommendationsPage }) },
      { path: '/search', lazy: async () => ({ Component: (await import('../pages/search')).SearchPage }) },
      { path: '/stats', lazy: async () => ({ Component: (await import('../pages/stats')).StatsPage }) },
      { path: '/friends', lazy: async () => ({ Component: (await import('../pages/friends')).FriendsPage }) },
      { path: '/friends/:linkId', lazy: async () => ({ Component: (await import('../pages/friends')).FriendPage }) },
      { path: '/settings', lazy: async () => ({ Component: (await import('../pages/settings')).SettingsPage }) },
      { path: '/admin/*', lazy: async () => ({ Component: (await import('../pages/admin')).AdminPage }) },
      { path: '/pro', lazy: async () => ({ Component: (await import('../pages/pro')).ProPage }) },
      { path: '*', element: <Navigate to="/" replace /> },
    ],
  },
];
