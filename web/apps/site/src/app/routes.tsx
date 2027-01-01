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
      { path: '/recommendations', lazy: pages['/recommendations'] },
      // открытый каталог: раздел, сезон, жанр
      { path: '/anime', lazy: pages['/anime'] },
      { path: '/anime/schedule', lazy: pages['/anime/schedule'] },
      { path: '/anime/:kind/:slug', lazy: pages['/anime'] },
      { path: '/manga', lazy: pages['/anime'] },
      { path: '/manga/:kind/:slug', lazy: pages['/anime'] },
      { path: '/anime/:ref', lazy: pages['/anime/:ref'] },
      { path: '/manga/:ref', lazy: pages['/manga/:ref'] },
      { path: '/character/:ref', lazy: pages['/character/:ref'] },
      { path: '/search', lazy: pages['/search'] },
      { path: '/identify', lazy: pages['/identify'] },
      { path: '/stats', lazy: pages['/stats'] },
      { path: '/profile', lazy: pages['/profile'] },
      { path: '/friends', lazy: pages['/friends'] },
      { path: '/friends/:linkId', lazy: async () => ({ Component: (await import('../pages/friends')).FriendPage }) },
      // настройки — шторка (`?settings=1`); старый адрес и ссылки на него ведут на главную с открытой шторкой
      { path: '/settings', element: <Navigate to={{ pathname: '/', search: '?settings=1' }} replace /> },
      { path: '/admin/*', lazy: async () => ({ Component: (await import('../pages/admin')).AdminPage }) },
      { path: '/pro', lazy: pages['/pro'] },
      { path: '/privacy', lazy: pages['/privacy'] },
      { path: '/sources', lazy: pages['/sources'] },
      { path: '*', element: <Navigate to="/" replace /> },
    ],
  },
];
