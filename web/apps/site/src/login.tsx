import '@fontsource/jetbrains-mono/400.css';
import '@fontsource/jetbrains-mono/700.css';
import '@fontsource/martian-mono/600.css';
import '@fontsource/martian-mono/800.css';
import '@anime-hub/ui/styles.css';
import { mountApp } from '@anime-hub/shell';
import { resources } from './app/resources';
import { LoginPage } from './pages/login';

// Отдельная точка входа: страница с собственным CSP (разрешён скрипт Telegram), приложение сайта её код не грузит.
void mountApp({ resources, page: <LoginPage /> });
