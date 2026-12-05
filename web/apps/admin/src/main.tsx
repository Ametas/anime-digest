import '@fontsource/jetbrains-mono/400.css';
import '@fontsource/jetbrains-mono/700.css';
import '@anime-hub/ui/styles.css';
import { mountApp } from '@anime-hub/shell';
import { resources } from './app/resources';
import { routes } from './app/routes';

// Админка живёт на хосте сайта под путём `/admin/` (vite `base`): маршруты считаются от него.
void mountApp({ resources, routes, basename: import.meta.env.BASE_URL.replace(/\/$/, '') });
