/**
 * Вход через Telegram без виджета: браузер уходит на `oauth.telegram.org/auth` в той же вкладке и возвращается на нашу страницу
 * с подписанными полями во фрагменте `#tgAuthResult=<base64 JSON>`. Фрагмент не уходит на сервер и в журналы; страница достаёт поля,
 * сразу убирает их из адреса (чтобы не остались в истории) и присылает в API вместе с меткой начатого входа.
 * Скрипта Telegram и всплывающих окон нет.
 */

/** Поля входа как Telegram их вернул: строки и числа. */
export type TelegramFields = Record<string, string | number>;

const RESULT_PREFIX = '#tgAuthResult=';
const STATE_KEY = 'ah:tg-login-state';

/** Адрес окна подтверждения Telegram. `origin` должен быть привязан к боту в BotFather (`/setdomain`). */
export function telegramAuthUrl(botId: string, origin: string, returnPath: string): string {
  const params = new URLSearchParams({ bot_id: botId, origin, return_to: `${origin}${returnPath}` });
  return `https://oauth.telegram.org/auth?${params.toString()}`;
}

/** `tgAuthResult`: JSON в base64 (бывает url-safe и без выравнивания), строки в UTF-8. Что не похоже на ответ Telegram — `null`. */
export function readTelegramResult(hash: string): TelegramFields | null {
  if (!hash.startsWith(RESULT_PREFIX)) return null;
  try {
    const b64 = decodeURIComponent(hash.slice(RESULT_PREFIX.length)).replace(/-/g, '+').replace(/_/g, '/');
    const bytes = Uint8Array.from(atob(b64 + '='.repeat((4 - (b64.length % 4)) % 4)), (c) => c.charCodeAt(0));
    const parsed: unknown = JSON.parse(new TextDecoder().decode(bytes));
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return null;
    const fields: TelegramFields = {};
    for (const [key, value] of Object.entries(parsed)) {
      if (typeof value !== 'string' && typeof value !== 'number') return null;
      fields[key] = value;
    }
    return typeof fields.hash === 'string' ? fields : null;
  } catch {
    return null;
  }
}

/** Убирает фрагмент из адреса, не создавая записи в истории. */
export function clearHash(): void {
  window.history.replaceState(null, '', window.location.pathname + window.location.search);
}

/** Метка начатого входа живёт в этой вкладке (`sessionStorage`) до возврата из Telegram. Недоступное хранилище — вход без метки не пройдёт. */
export function rememberLoginState(state: string): void {
  try {
    window.sessionStorage.setItem(STATE_KEY, state);
  } catch {
    /* хранилище закрыто: вход упрётся в проверку метки и покажет понятную ошибку */
  }
}

/** Забирает метку: вторая попытка с той же меткой невозможна. */
export function takeLoginState(): string {
  try {
    const state = window.sessionStorage.getItem(STATE_KEY) ?? '';
    window.sessionStorage.removeItem(STATE_KEY);
    return state;
  } catch {
    return '';
  }
}
