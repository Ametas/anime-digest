import { ApiError, createSiteClient } from '@anime-hub/api/site';
import { retryable } from '@anime-hub/shell';
import type { AiAsk, AiReply } from './model';

/** Пауза между запросами ответа. */
const PAUSE_MS = 1000;
/** Один запрос короткий: модель думает без нас. Дольше — значит, соединение мертво, хотя браузер этого ещё не заметил. */
const REQUEST_MS = 15_000;
/** Сколько терпим обрыв или перезапуск сервера, прежде чем спросить человека. */
const LOST_MS = 60_000;

/** Связи нет дольше терпимого. Вопрос мог дойти, и ответ на него ждёт: повтор с тем же номером его заберёт. */
export class MascotLost extends Error {}

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
/** Обрыв, сбой сервера и лимит частоты проходят сами; исчерпанный дневной лимит (тоже `429`) — нет. */
const passes = (error: unknown) => retryable(error) && !(error instanceof ApiError && error.code === 'limit_exceeded');

/**
 * Вопрос маскоту: сервер принимает его сразу, ответ забираем по номеру. Обрыв ответ не теряет: продолжаем спрашивать, когда связь вернётся. Если не дошло
 * подтверждение приёма, отправляем вопрос ещё раз с тем же номером: второго хода он не тратит.
 */
export async function askMascot(body: AiAsk): Promise<AiReply> {
  const client = createSiteClient();
  let accepted = false;
  let lostAt: number | null = null;
  for (;;) {
    const signal = AbortSignal.timeout(REQUEST_MS);
    try {
      const { data } = accepted
        ? await client.GET('/v1/me/recommendations/ai/{id}', { signal, params: { path: { id: body.id } } })
        : await client.POST('/v1/me/recommendations/ai', { signal, body });
      accepted = true;
      lostAt = null;
      if (data?.status === 'done' && data.reply) return data.reply;
      if (data?.status === 'failed') break;
    } catch (error) {
      if (!passes(error)) throw error;
      lostAt ??= Date.now();
      if (Date.now() - lostAt >= LOST_MS) throw new MascotLost();
    }
    await pause(PAUSE_MS);
  }
  throw new Error('the mascot did not answer');
}
