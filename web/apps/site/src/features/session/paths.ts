import { closeInTelegram, inTelegram } from '../telegram';

/** Страница входа: отдельная HTML-страница, не маршрут SPA. */
export const LOGIN_PAGE = '/login.html';

/** После выхода: на страницу входа, а внутри Telegram приложение закрывается — там следующий запуск сам войдёт снова. */
export function leave(): void {
  if (inTelegram()) closeInTelegram();
  else window.location.assign(LOGIN_PAGE);
}
