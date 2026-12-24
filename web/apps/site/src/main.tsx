import '@fontsource/jetbrains-mono/400.css';
import '@fontsource/jetbrains-mono/700.css';
import '@fontsource/martian-mono/600.css';
import '@fontsource/martian-mono/800.css';
import '@anime-hub/ui/styles.css';
import { mountApp } from '@anime-hub/shell';
import { resources } from './app/resources';
import { routes } from './app/routes';
import { inTelegram, showInTelegram, startInTelegram } from './features/telegram';
import { readArrival } from './features/visits';

async function start() {
  // внутри Telegram вход происходит до первого экрана; в браузере это пустой шаг
  await startInTelegram();
  readArrival(inTelegram() ? 'miniapp' : undefined);
  await mountApp({ resources, routes });
  showInTelegram();
}

void start();
