/** Коды причин отказа входа (`extra.reason` ответа `login_rejected`) и сбоев вокруг него. */
const KNOWN = ['state', 'signature', 'expired', 'replay', 'malformed', 'rate', 'disabled', 'internal'] as const;
export type LoginErrorCode = (typeof KNOWN)[number];

/** Код ошибки из `?error=`; незнакомое значение не показываем как есть, а сводим к `internal`. */
export function loginErrorFromSearch(search: string): LoginErrorCode | null {
  const raw = new URLSearchParams(search).get('error');
  if (raw === null) return null;
  return KNOWN.find((code) => code === raw) ?? 'internal';
}

/** Причина отказа из ответа API: `login_rejected` несёт её в `extra.reason`, лимит — `rate`, остальное — `internal`. */
export function loginErrorFromProblem(status: number, problem: unknown): LoginErrorCode {
  if (status === 429) return 'rate';
  const reason = (problem as { extra?: { reason?: unknown } } | null)?.extra?.reason;
  return KNOWN.find((code) => code === reason) ?? 'internal';
}
