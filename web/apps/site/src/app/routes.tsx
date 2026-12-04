import { Navigate, type RouteObject } from 'react-router';
import { Layout } from './Layout';
import { stubRoute } from './stub';

/** Маршруты сайта. Экраны грузятся лениво: у каждого свой чанк. Пока готова только главная, остальное — заглушки W3. */
export const routes: RouteObject[] = [
  {
    // Всё внутри — только по сессии (SessionGate); страница входа — отдельный HTML, не маршрут.
    Component: Layout,
    children: [
      { path: '/', lazy: async () => ({ Component: (await import('../pages/home')).HomePage }) },
      { path: '/diary', lazy: async () => ({ Component: (await import('../pages/diary')).DiaryPage }) },
      stubRoute('schedule'),
      { path: '/search', lazy: async () => ({ Component: (await import('../pages/search')).SearchPage }) },
      stubRoute('stats'),
      { path: '/settings', lazy: async () => ({ Component: (await import('../pages/settings')).SettingsPage }) },
      stubRoute('pro'),
      { path: '*', element: <Navigate to="/" replace /> },
    ],
  },
];
