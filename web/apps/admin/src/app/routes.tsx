import { Navigate, type RouteObject } from 'react-router';

/** Маршруты админки; разделы добавляются задачей W4, каждый лениво. */
export const routes: RouteObject[] = [
  { path: '/', lazy: async () => ({ Component: (await import('../pages/overview')).OverviewPage }) },
  { path: '*', element: <Navigate to="/" replace /> },
];
