import { closeInTelegram, inTelegram } from '../telegram';

/** Страница входа на языке этой страницы: отдельная HTML-страница, не маршрут SPA. */
export const loginPage = () => (document.documentElement.lang === 'en' ? '/login.html?lang=en' : '/login.html');

/** После выхода: на страницу входа, а внутри Telegram приложение закрывается — там следующий запуск сам войдёт снова. */
export function leave(): void {
  if (inTelegram()) closeInTelegram();
  else window.location.assign(loginPage());
}
