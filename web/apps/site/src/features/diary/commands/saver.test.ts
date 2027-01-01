import { QueryClient } from '@tanstack/react-query';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { CommandRow, CommandValues } from './model';
import { createSaver, type Saver } from './saver';

interface Stored extends CommandValues { updated_at: string }
interface Call { method: string; path: string; body: Record<string, unknown> }

const db = new Map<number, Stored>();
let calls: Call[] = [];
/** Вмешательство в запрос: вернуть ответ, бросить обрыв или пропустить (`undefined`). */
let intercept: (call: Call, apply: () => Response) => Response | Promise<Response> | undefined;
let clock = 0;
const stamp = () => `2027-01-01T00:00:${String(++clock).padStart(2, '0')}Z`;

const json = (status: number, body: unknown, headers: Record<string, string> = {}) =>
  new Response(JSON.stringify(body), { status, headers: { 'content-type': status < 400 ? 'application/json' : 'application/problem+json', ...headers } });
const problem = (status: number, code: string, extra?: unknown, headers?: Record<string, string>) => json(status, { type: 'x', title: 'x', status, code, detail: 'x', extra }, headers);
const entry = (id: number) => ({ title: { id }, ...db.get(id)! });
const edit = (id: number, values: Partial<CommandValues>) => db.set(id, { ...db.get(id)!, ...values, updated_at: stamp() });

/** Пересчёт, как его делает API: относительная команда идёт от текущей записи, расхождение значений просит подтверждения. */
function refresh(row: CommandRow): Response {
  const now = db.get(row.title_id!);
  if (!now) return json(200, { rows: [], questions: [], unparsed: [], notice: 'dropped' });
  const before = { progress: now.progress, status: now.status, rating: now.rating };
  const delta = row.intent.delta;
  const after = { ...before, ...(delta == null ? { progress: row.intent.progress ?? before.progress } : { progress: before.progress + delta }) };
  const moved = row.before == null || row.before.progress !== before.progress || row.before.status !== before.status;
  const changed = after.progress === before.progress ? [] : ['progress'];
  return json(200, { rows: [{ ...row, action: 'patch', before, after, changed, patch: { progress: after.progress }, updated_at: now.updated_at, issue: moved ? 'stale_entry' : null }], questions: [], unparsed: [] });
}

function serve({ method, path, body }: Call): Response {
  const id = Number(/entries\/(\d+)$/.exec(path)?.[1]);
  if (path.endsWith('/commands/preview')) return refresh((body.draft as { rows: CommandRow[] }).rows[0]!);
  if (method === 'PATCH') {
    const { expected_updated_at, ...values } = body;
    if (!db.has(id)) return problem(404, 'not_found');
    if (expected_updated_at !== db.get(id)!.updated_at) return problem(409, 'conflict');
    edit(id, values);
    return json(200, entry(id));
  }
  if (method === 'POST' && path.endsWith('/entries')) {
    const created = body.title_id as number;
    if (db.has(created)) return json(200, { created: false, entry: entry(created) });
    db.set(created, { progress: 0, status: 'watching', rating: null, ...(body as Partial<CommandValues>), updated_at: stamp() });
    return json(201, { created: true, entry: entry(created) });
  }
  return db.has(id) ? json(200, entry(id)) : problem(404, 'not_found');
}

const writes = () => calls.filter((c) => c.method === 'PATCH' || (c.method === 'POST' && !c.path.endsWith('preview')));

/** Строка черновика «ещё `delta`» к текущей записи или новая запись с прогрессом. */
function row(id: number, delta: number): CommandRow {
  const now = db.get(id);
  const before = now ? { progress: now.progress, status: now.status, rating: now.rating } : null;
  const after = { progress: (now?.progress ?? 0) + delta, status: 'watching', rating: null };
  return {
    id: `r${id}`, title_id: id, title: { id, name: `Тайтл ${id}` }, action: now ? 'patch' : 'create', before, after, included: true, issue: null,
    intent: now ? { delta } : { progress: delta }, patch: { progress: after.progress }, changed: ['progress'], choices: [], updated_at: now?.updated_at ?? null,
  } as unknown as CommandRow;
}

let client: QueryClient;
let saver: Saver;
const states = () => saver.snapshot().rows.map((r) => (r.state.kind === 'failed' ? r.state.why : r.state.kind));
const settled = () => vi.waitFor(() => expect(saver.snapshot().busy).toBe(false));

beforeEach(() => {
  db.clear();
  calls = [];
  clock = 0;
  intercept = () => undefined;
  for (const id of [1, 2, 3]) db.set(id, { progress: 12, status: 'watching', rating: null, updated_at: stamp() });
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const call = { method: req.method, path: new URL(req.url).pathname.replace('/api', ''), body: req.method === 'GET' ? {} : await req.clone().json() as Record<string, unknown> };
    calls.push(call);
    return (await intercept(call, () => serve(call))) ?? serve(call);
  });
  client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  saver = createSaver(client);
});
afterEach(() => { saver.close(); vi.unstubAllGlobals(); });

describe('сохранение набора команд', () => {
  it('пишет по порядку с версией записи и обновляет кеш карточки', async () => {
    client.setQueryData(['diary', 'entry', 1], entry(1));
    const version = db.get(1)!.updated_at;
    saver.save([row(1, 2), row(5, 3)]);
    await settled();
    expect(states()).toEqual(['saved', 'saved']);
    expect(writes().map((c) => c.body)).toEqual([{ progress: 14, expected_updated_at: version }, { title_id: 5, progress: 3 }]);
    expect(client.getQueryData(['diary', 'entry', 1])).toMatchObject({ progress: 14 });
  });

  it('двойное нажатие не отправляет набор второй раз', async () => {
    const rows = [row(1, 2)];
    saver.save(rows);
    saver.save(rows);
    await settled();
    expect(writes()).toHaveLength(1);
  });

  it('правка заметки из бота вопроса не вызывает', async () => {
    const rows = [row(1, 2)];
    edit(1, {});
    saver.save(rows);
    await settled();
    expect(states()).toEqual(['saved']);
    expect(db.get(1)!.progress).toBe(14);
  });

  it('12 → 13 между предпросмотром и записью: 15 сохраняется только после подтверждения', async () => {
    const rows = [row(1, 2), row(2, 1)];
    edit(1, { progress: 13 });
    saver.save(rows);
    await settled();
    expect(states()).toEqual(['changed', 'saved']);
    expect(saver.snapshot().rows[0]!.row).toMatchObject({ before: { progress: 13 }, after: { progress: 15 } });
    expect(db.get(1)!.progress).toBe(13);
    saver.confirm('r1');
    await settled();
    expect(db.get(1)!.progress).toBe(15);
    expect(writes().filter((c) => c.path.endsWith('/2'))).toHaveLength(1);
  });

  it('один успех из трёх: вопрос и обрыв не повторяют сохранённое', async () => {
    const rows = [row(1, 1), row(2, 2), row(3, 1)];
    edit(2, { progress: 13 });
    intercept = (call) => (call.path.endsWith('/3') ? Promise.reject(new TypeError('Failed to fetch')) : undefined);
    saver.save(rows);
    await settled();
    expect(states()).toEqual(['saved', 'changed', 'unclear']);
    expect(saver.snapshot().stop).toBe('lost');
    saver.retry('r3');
    saver.retry('r1');
    expect(saver.snapshot().busy).toBe(false);
    intercept = () => undefined;
    await saver.check('r3');
    expect(states()).toEqual(['saved', 'changed', 'ready']);
    saver.skip('r2');
    saver.retry('r3');
    await settled();
    expect(states()).toEqual(['saved', 'skipped', 'saved']);
    expect(writes().filter((c) => c.path.endsWith('/1'))).toHaveLength(1);
  });

  it('ответ потерян после записи: сверка находит её и ничего не отправляет', async () => {
    intercept = (call, apply) => {
      if (call.method === 'GET' || call.path.endsWith('preview')) return undefined;
      apply();
      return Promise.reject(new TypeError('Failed to fetch'));
    };
    saver.save([row(1, 2), row(5, 3)]);
    await settled();
    expect(states()).toEqual(['unclear', 'waiting']);
    await saver.check('r1');
    saver.resume();
    await settled();
    await saver.check('r5');
    expect(states()).toEqual(['saved', 'saved']);
    expect(writes()).toHaveLength(2);
  });

  it('запись появилась сама: совпавшая — «уже так», другая ждёт решения', async () => {
    const rows = [row(5, 3), row(6, 3)];
    db.set(5, { progress: 3, status: 'watching', rating: null, updated_at: stamp() });
    db.set(6, { progress: 1, status: 'watching', rating: null, updated_at: stamp() });
    saver.save(rows);
    await settled();
    expect(states()).toEqual(['same', 'changed']);
    expect(db.get(6)!.progress).toBe(1);
    saver.confirm('r6');
    await settled();
    expect(writes().at(-1)).toMatchObject({ method: 'PATCH', body: { progress: 3 } });
  });

  it('лимит тарифа останавливает создания, но не изменения', async () => {
    intercept = (call) => (call.path.endsWith('/entries') ? problem(429, 'limit_exceeded', { used: 50, limit: 50 }) : undefined);
    saver.save([row(5, 1), row(6, 1), row(1, 1)]);
    await settled();
    expect(states()).toEqual(['limit', 'limit', 'saved']);
    expect(saver.snapshot().rows[1]!.state).toMatchObject({ used: 50, limit: 50 });
    expect(writes()).toHaveLength(2);
  });

  it('ограничение частоты ставит очередь на паузу до нажатия', async () => {
    intercept = (call) => (call.path.endsWith('/1') ? problem(429, 'rate_limited', undefined, { 'retry-after': '7' }) : undefined);
    saver.save([row(1, 1), row(2, 1)]);
    await settled();
    expect(states()).toEqual(['rate', 'waiting']);
    expect(saver.snapshot().rows[0]!.state).toMatchObject({ retryAfter: 7 });
    intercept = () => undefined;
    saver.retry('r1');
    await settled();
    expect(states()).toEqual(['saved', 'saved']);
  });

  it.each([[401, 'unauthorized', 'login'], [403, 'forbidden', 'forbidden']])('%i останавливает набор насовсем', async (status, code, why) => {
    intercept = (call) => (call.path.endsWith('/1') ? problem(status, code) : undefined);
    saver.save([row(1, 1), row(2, 1)]);
    await settled();
    intercept = () => undefined;
    saver.resume();
    saver.retry('r1');
    await settled();
    expect(states()).toEqual([why, 'waiting']);
    expect(writes()).toHaveLength(1);
  });

  it('400 и 404 не мешают остальным и не повторяются', async () => {
    const rows = [row(1, 1), row(2, 1), row(3, 1)];
    db.delete(2);
    intercept = (call) => (call.path.endsWith('/1') ? problem(400, 'invalid_payload') : undefined);
    saver.save(rows);
    await settled();
    expect(states()).toEqual(['invalid', 'gone', 'saved']);
    saver.retry('r1');
    saver.retry('r2');
    expect(states()).toEqual(['invalid', 'gone', 'saved']);
  });

  it('закрытие во время отправки: текущая строка доходит, следующая не начинается', async () => {
    let finish = () => {};
    const gate = new Promise<void>((resolve) => { finish = resolve; });
    intercept = async (_call, apply) => { await gate; return apply(); };
    saver.save([row(1, 2), row(2, 2)]);
    await vi.waitFor(() => expect(writes()).toHaveLength(1));
    saver.close();
    finish();
    await vi.waitFor(() => expect(client.getQueryData(['diary', 'entry', 1])).toMatchObject({ progress: 14 }));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(writes()).toHaveLength(1);
    expect(db.get(2)!.progress).toBe(12);
  });

  it('пауза в фоне держит следующую строку до «Продолжить»', async () => {
    intercept = () => { saver.pause(); return undefined; };
    saver.save([row(1, 2), row(2, 2)]);
    await settled();
    expect(states()).toEqual(['saved', 'waiting']);
    expect(saver.snapshot().stop).toBe('paused');
    intercept = () => undefined;
    saver.resume();
    await settled();
    expect(states()).toEqual(['saved', 'saved']);
  });
});
