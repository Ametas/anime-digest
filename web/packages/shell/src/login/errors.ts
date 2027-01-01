/** Коды причин отказа входа (`extra.reason` ответа `login_rejected`) и сбоев вокруг него. */
const KNOWN = ['state', 'signature', 'expired', 'replay', 'malformed', 'rate', 'disabled', 'denied', 'provider', 'session', 'merge', 'taken', 'another', 'busy', 'internal'] as const;
export type LoginErrorCode = (typeof KNOWN)[number];

/** Причина отказа из ответа API: `login_rejected` несёт её в `extra.reason`, лимит — `rate`, остальное — `internal`. */
export function loginErrorFromProblem(status: number, problem: unknown): LoginErrorCode {
  if (status === 429) return 'rate';
  const reason = (problem as { extra?: { reason?: unknown } } | null)?.extra?.reason;
  return KNOWN.find((code) => code === reason) ?? 'internal';
}
