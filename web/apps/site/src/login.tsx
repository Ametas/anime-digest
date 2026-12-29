import '@fontsource/jetbrains-mono/400.css';
import '@fontsource/jetbrains-mono/700.css';
import '@fontsource/martian-mono/600.css';
import '@fontsource/martian-mono/800.css';
import '@anime-hub/ui/styles.css';
import { mountApp } from '@anime-hub/shell';
import { pickLanguage } from '@anime-hub/i18n';
import { resources } from './app/resources';
import { startIn } from './features/language';
import { LoginPage } from './pages/login';

// Отдельная точка входа: страница возврата из Telegram, приложение сайта её код не грузит.
// Язык — в адресе (`?lang=en`, `loginPage()`): Telegram возвращает на него же.
void startIn(pickLanguage(new URLSearchParams(window.location.search).get('lang')), resources).then((start) => mountApp({ ...start, page: <LoginPage /> }));
