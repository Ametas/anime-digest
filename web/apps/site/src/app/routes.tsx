import { Navigate, type RouteObject } from 'react-router';
import { stubRoute } from './stub';

/** Маршруты сайта. Экраны грузятся лениво: у каждого свой чанк. Пока готова только главная, остальное — заглушки W3. */
export const routes: RouteObject[] = [
  { path: '/', lazy: async () => ({ Component: (await import('../pages/home')).HomePage }) },
  stubRoute('diary'),
  stubRoute('schedule'),
  stubRoute('search'),
  stubRoute('stats'),
  stubRoute('settings'),
  stubRoute('pro'),
  { path: '*', element: <Navigate to="/" replace /> },
];
