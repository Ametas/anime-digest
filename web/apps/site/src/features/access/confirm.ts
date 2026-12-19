import { ApiError, createSiteClient } from '@anime-hub/api/site';

/**
 * Подтверждение опасного действия в боте хаба (S2, `docs/web-design.md`, §6.5а). API отвечает `428 confirmation_required`, человек нажимает
 * «Подтвердить» в Telegram, сайт узнаёт об этом опросом и повторяет запрос с заголовком `X-Confirmation`. Подтвердить сам себя сайт не может:
 * решение принимает только бот хаба, поэтому скрипт в странице действие не завершит.
 */

/** Запрос подтверждения из ответа API: код, ссылка на бота (может не быть), сколько секунд живёт. */
export interface PendingConfirmation {
  id: string;
  botUrl: string | null;
  expiresIn: number;
}

export type ConfirmOutcome = 'approved' | 'denied' | 'expired';

/** Отказ в боте или истёкший запрос: экран показывает свой текст. */
export class ConfirmFailure extends Error {
  constructor(readonly outcome: Exclude<ConfirmOutcome, 'approved'>) {
    super(outcome);
  }
}

const POLL_MS = 2000;
const DEFAULT_TTL_SECS = 300;

/** Ответ `428 confirmation_required` → запрос подтверждения; любая другая ошибка → `null`. */
export function pendingOf(error: unknown): PendingConfirmation | null {
  if (!(error instanceof ApiError) || error.code !== 'confirmation_required') return null;
  const extra = (error.extra ?? {}) as { id?: unknown; bot_url?: unknown; expires_in?: unknown };
  if (typeof extra.id !== 'string') return null;
  return {
    id: extra.id,
    botUrl: typeof extra.bot_url === 'string' ? extra.bot_url : null,
    expiresIn: typeof extra.expires_in === 'number' ? extra.expires_in : DEFAULT_TTL_SECS,
  };
}

function pause(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted) return reject(signal.reason);
    const timer = setTimeout(resolve, ms);
    signal?.addEventListener('abort', () => { clearTimeout(timer); reject(signal.reason); }, { once: true });
  });
}

/** Ждёт решения в боте: опрос раз в 2 секунды до срока запроса. `404` — запрос истёк или уже использован. Сбой сети — пробуем дальше. */
export async function waitForDecision(pending: PendingConfirmation, signal?: AbortSignal): Promise<ConfirmOutcome> {
  const api = createSiteClient();
  const deadline = Date.now() + pending.expiresIn * 1000;
  while (Date.now() < deadline) {
    try {
      const { data } = await api.GET('/v1/me/confirmations/{id}', { params: { path: { id: pending.id } }, signal });
      if (data?.decision === 'approved' || data?.decision === 'denied') return data.decision;
    } catch (error) {
      if (signal?.aborted) throw error;
      if (error instanceof ApiError && error.status === 404) return 'expired';
    }
    await pause(POLL_MS, signal);
  }
  return 'expired';
}

/**
 * Выполняет опасный запрос. Ответ `428` — показывает ожидание (`onWait` с запросом), ждёт решения и повторяет запрос с кодом;
 * по окончании ожидания `onWait(null)`. Отказ и истечение — [`ConfirmFailure`], остальные ошибки пробрасываются как есть.
 */
export async function withConfirmation(
  send: (headers?: Record<string, string>) => Promise<unknown>,
  onWait: (pending: PendingConfirmation | null) => void,
  signal?: AbortSignal,
): Promise<void> {
  try {
    await send();
    return;
  } catch (error) {
    const pending = pendingOf(error);
    if (!pending) throw error;
    onWait(pending);
    try {
      const outcome = await waitForDecision(pending, signal);
      if (outcome !== 'approved') throw new ConfirmFailure(outcome);
      await send({ 'X-Confirmation': pending.id });
    } finally {
      onWait(null);
    }
  }
}
