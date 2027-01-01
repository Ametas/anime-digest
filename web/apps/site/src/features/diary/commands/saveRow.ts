import { ApiError, createSiteClient } from '@anime-hub/api/site';
import type { MutationOptions, QueryClient } from '@tanstack/react-query';
import { addToDiaryOptions } from '../../search/hooks';
import { patchEntryOptions } from '../hooks';
import type { Entry } from '../model';
import { type CommandRow, changes, sameValues, toDraftRow } from './model';

/** Почему строка не сохранилась. Тексты и кнопки выбирает окно. */
export type Failure =
  | { why: 'invalid' | 'forbidden' | 'gone' | 'source' | 'conflict' | 'login' }
  | { why: 'limit'; used?: number; limit?: number }
  | { why: 'rate'; retryAfter?: number }
  /** Ответа нет, и неизвестно, сохранилось ли: сначала сверка. */
  | { why: 'unclear' };

export type SaveState =
  | { kind: 'waiting' | 'saving' | 'skipped' }
  /** `entry` — что записал API. */
  | { kind: 'saved'; entry: Entry }
  /** Запись уже такая. */
  | { kind: 'same' }
  /** Запись изменилась: строка пересчитана и ждёт решения. */
  | { kind: 'changed' }
  /** Сверка показала, что изменения нет: можно повторить. */
  | { kind: 'ready' }
  | ({ kind: 'failed' } & Failure);

/** Почему остановилась вся очередь, а не одна строка. */
export type Stop = 'login' | 'blocked' | 'rate' | 'lost' | 'paused';

export interface Outcome { row: CommandRow; state: SaveState; stop?: Stop }

/** Окно закрыли, пока строка ждала очереди: запрос не уходит. */
class Closed extends Error {}

const TIMEOUT = 30_000;

/**
 * Запускает общую мутацию записи вне хука: очередь по тайтлу и обновление кешей те же, что у карточки. Без сети запрос не откладывается
 * (`networkMode: 'always'`), иначе он ушёл бы сам после её появления.
 */
function run<Data, Vars, Context>(client: QueryClient, options: MutationOptions<Data, Error, Vars, Context>, vars: Vars, active: () => boolean) {
  const send = options.mutationFn!;
  const mutation = client.getMutationCache().build(client, {
    ...options,
    retry: false,
    networkMode: 'always',
    mutationFn: async (v: Vars, context) => {
      if (!active()) throw new Closed();
      let timer: ReturnType<typeof setTimeout> | undefined;
      const late = new Promise<never>((_, reject) => { timer = setTimeout(() => reject(new Error('timeout')), TIMEOUT); });
      try {
        return await Promise.race([send(v, context), late]);
      } finally {
        clearTimeout(timer);
      }
    },
  });
  return mutation.execute(vars);
}

/** Отправляет строку. `created: false` у новой записи — она появилась без нас и не изменилась. */
async function send(client: QueryClient, row: CommandRow, active: () => boolean): Promise<{ entry: Entry; untouched: boolean }> {
  const patch = row.patch!;
  if (row.action === 'patch') {
    const body = { progress: patch.progress ?? undefined, status: patch.status ?? undefined, rating: patch.rating, expected_updated_at: row.updated_at! };
    const entry = await run(client, patchEntryOptions(client, row.title_id!), { titleId: row.title_id!, body }, active);
    return { entry, untouched: false };
  }
  const target = row.action === 'create'
    ? { kind: 'title' as const, id: row.title_id! }
    : { kind: 'source' as const, source: row.source!, externalId: row.external_id!, media: 'anime' as const };
  const values = { status: patch.status ?? undefined, progress: patch.progress ?? undefined, rating: patch.rating ?? undefined };
  const { entry, created } = await run(client, addToDiaryOptions(client), { ...target, ...values }, active);
  return { entry, untouched: !created };
}

/** Строка, пересчитанная от текущей записи; `null` — тайтл или запись больше недоступны. */
export async function recount(row: CommandRow): Promise<CommandRow | null> {
  const body = { lang: 'ru' as const, edit: { refresh: true }, draft: { rows: [toDraftRow(row)], questions: [] } };
  const { rows } = (await createSiteClient().POST('/v1/me/diary/commands/preview', { body })).data!;
  return rows[0] ?? null;
}

const failed = (row: CommandRow, failure: Failure, stop?: Stop): Outcome => ({ row, state: { kind: 'failed', ...failure }, stop });

/** Код ошибки → состояние строки и очереди. Текст `detail` не разбираем. */
function failure(row: CommandRow, error: unknown): Outcome {
  if (error instanceof Closed) return { row, state: { kind: 'waiting' }, stop: 'paused' };
  if (!(error instanceof ApiError) || error.status >= 500) return failed(row, { why: 'unclear' }, 'lost');
  switch (error.status) {
    case 400: return failed(row, { why: 'invalid' });
    case 401: return failed(row, { why: 'login' }, 'login');
    // запрет, о котором известно, что он только про эту возможность тарифа, остальным не мешает
    case 403: return failed(row, { why: 'forbidden' }, error.code === 'feature_disabled' ? undefined : 'blocked');
    case 404: return failed(row, { why: 'gone' });
    case 409: return failed(row, { why: 'source' });
    case 429: {
      if (error.code !== 'limit_exceeded') return failed(row, { why: 'rate', retryAfter: error.retryAfterSecs }, 'rate');
      const extra = (error.extra ?? {}) as { used?: number; limit?: number };
      return failed(row, { why: 'limit', used: extra.used, limit: extra.limit });
    }
    default: return failed(row, { why: 'invalid' });
  }
}

/** Что показал пересчёт после расхождения версий. */
function afterRecount(row: CommandRow, fresh: CommandRow | null): Outcome {
  if (!fresh) return failed(row, { why: 'gone' });
  if (fresh.issue && fresh.issue !== 'stale_entry') return failed(fresh, { why: 'invalid' });
  if (!changes(fresh) || sameValues(fresh.before, fresh.after)) return { row: fresh, state: { kind: 'same' } };
  return { row: { ...fresh, issue: null }, state: { kind: fresh.issue ? 'changed' : 'ready' } };
}

async function conflict(row: CommandRow): Promise<Outcome> {
  try {
    return afterRecount(row, await recount(row));
  } catch {
    // запись точно не изменилась, но новой версии мы не узнали
    return failed(row, { why: 'conflict' }, 'lost');
  }
}

const isConflict = (row: CommandRow, error: unknown) => row.action === 'patch' && error instanceof ApiError && error.status === 409;

/** Сохраняет одну строку. Расхождение только версии (заметка из бота) повторяет один раз сама, второе расхождение — уже вопрос. */
export async function saveRow(client: QueryClient, row: CommandRow, active: () => boolean): Promise<Outcome> {
  let current = row;
  for (let second = false; ; second = true) {
    try {
      const { entry, untouched } = await send(client, current, active);
      if (!untouched) return { row: current, state: { kind: 'saved', entry } };
      if (sameValues(entry, current.after)) return { row: current, state: { kind: 'same' } };
      const found = await conflict(current);
      return found.state.kind === 'ready' ? { ...found, state: { kind: 'changed' } } : found;
    } catch (error) {
      if (!isConflict(current, error)) return failure(current, error);
      const found = await conflict(current);
      if (found.state.kind !== 'ready') return found;
      if (second) return { ...found, state: { kind: 'changed' } };
      current = found.row;
    }
  }
}

/** Сверка после потерянного ответа: сохранилось, изменилось иначе или можно повторить. Сама ничего не сохраняет. */
export async function checkRow(client: QueryClient, row: CommandRow): Promise<Outcome> {
  try {
    if (row.title_id == null) return afterCheck(row, await recount(row));
    let entry: Entry | null = null;
    try {
      entry = (await createSiteClient().GET('/v1/me/diary/entries/{title_id}', { params: { path: { title_id: row.title_id } } })).data!;
    } catch (error) {
      if (!(error instanceof ApiError) || error.status !== 404) throw error;
    }
    if (entry) {
      await client.invalidateQueries({ queryKey: ['diary'], predicate: (q) => !['settings', 'list-view'].includes(String(q.queryKey[1])) });
      if (sameValues(entry, row.after)) return { row, state: { kind: 'saved', entry } };
      if (entry.updated_at === row.updated_at) return { row, state: { kind: 'ready' } };
    } else if (row.action === 'create') {
      return { row, state: { kind: 'ready' } };
    }
    return afterCheck(row, await recount(row));
  } catch (error) {
    const found = failure(row, error);
    return found.state.kind === 'failed' && (found.state.why === 'login' || found.state.why === 'rate') ? found : failed(row, { why: 'unclear' }, 'lost');
  }
}

/** У источника до записи тайтла в каталоге нет, поэтому пересчёт отвечает и за «сохранилось ли»: тогда строка уже про запись. */
function afterCheck(row: CommandRow, fresh: CommandRow | null): Outcome {
  return fresh && sameValues(fresh.before, row.after) ? { row: fresh, state: { kind: 'same' } } : afterRecount(row, fresh);
}
