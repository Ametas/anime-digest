import { Navigate, type RouteObject } from 'react-router';
import { pages } from './pages';
import { Layout } from './Layout';

/** Маршруты сайта. Экраны грузятся лениво: у каждого свой чанк. */
export const routes: RouteObject[] = [
  {
    // Всё внутри — только по сессии (SessionGate); страница входа — отдельный HTML, не маршрут.
    Component: Layout,
    children: [
      { path: '/', lazy: pages['/'] },
      { path: '/diary', lazy: pages['/diary'] },
      { path: '/schedule', lazy: pages['/schedule'] },
      { path: '/recommendations', lazy: async () => ({ Component: (await import('../pages/recommendations')).RecommendationsPage }) },
      { path: '/search', lazy: pages['/search'] },
      { path: '/identify', lazy: pages['/identify'] },
      { path: '/stats', lazy: pages['/stats'] },
      { path: '/profile', lazy: pages['/profile'] },
      { path: '/friends', lazy: pages['/friends'] },
      { path: '/friends/:linkId', lazy: async () => ({ Component: (await import('../pages/friends')).FriendPage }) },
      { path: '/settings', lazy: pages['/settings'] },
      { path: '/admin/*', lazy: async () => ({ Component: (await import('../pages/admin')).AdminPage }) },
      { path: '/pro', lazy: pages['/pro'] },
      { path: '*', element: <Navigate to="/" replace /> },
    ],
  },
];
