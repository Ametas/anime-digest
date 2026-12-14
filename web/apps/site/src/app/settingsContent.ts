import { queryOptions } from '@tanstack/react-query';
import { preload } from '../preload';

const loadSettings = () => import('../pages/settings');

/** Содержимое шторки настроек (панели из нескольких фич) грузится отдельным чанком при первом открытии или по намерению (наведение, фокус). */
export const settingsContent = queryOptions({
  queryKey: ['settings-content'],
  queryFn: loadSettings,
  networkMode: 'always',
  staleTime: Infinity,
  retry: false,
});

export const preloadSettings = () => preload(loadSettings);
