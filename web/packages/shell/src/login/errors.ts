/** Коды причин, с которыми API возвращает на страницу входа (`/v1/auth/telegram/callback`). */
const KNOWN = ['state', 'signature', 'expired', 'replay', 'malformed', 'rate', 'disabled', 'internal'] as const;
export type LoginErrorCode = (typeof KNOWN)[number];

/** Код ошибки из `?error=`; незнакомое значение не показываем как есть, а сводим к `internal`. */
export function loginErrorFromSearch(search: string): LoginErrorCode | null {
  const raw = new URLSearchParams(search).get('error');
  if (raw === null) return null;
  return KNOWN.find((code) => code === raw) ?? 'internal';
}
