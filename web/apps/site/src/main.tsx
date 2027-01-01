import '@fontsource/jetbrains-mono/400.css';
import '@fontsource/jetbrains-mono/700.css';
import '@fontsource/martian-mono/600.css';
import '@fontsource/martian-mono/800.css';
import '@anime-hub/ui/styles.css';
import { mountApp } from '@anime-hub/shell';
import { resources } from './app/resources';
import { routes } from './app/routes';
import { addressBase, addressLanguage, readChoice, startIn } from './features/language';
import { showInTelegram, startInTelegram } from './features/telegram';
import { readArrival } from './features/visits';

async function start() {
  // внутри Telegram вход происходит до первого экрана; в браузере это пустой шаг
  readArrival(await startInTelegram());
  readChoice();
  // `/en/…` — английские открытые страницы: внутри сайта их адреса те же, приставку добавляет маршрутизатор
  await mountApp({ ...(await startIn(addressLanguage(), resources)), routes, basename: addressBase() });
  showInTelegram();
}

void start();
