import { ApiError, createSiteClient } from '@anime-hub/api/site';
import type { components } from '@anime-hub/api/site';
import { changes, type CommandDraft, type CommandEdit, type CommandPreview, type CommandQuestion, type CommandRow, savable, toDraftQuestion, toDraftRow } from './model';

export type CommandLang = components['schemas']['CommandLang'];
type Notice = components['schemas']['CommandNotice'];
export type Fragment = components['schemas']['CommandUnparsed'];

/** Почему разбор не удался. Прежний черновик при этом остаётся. */
export interface Trouble {
  why: 'rate' | 'invalid' | 'closed' | 'login' | 'forbidden' | 'offline' | 'interrupted';
  seconds?: number;
}

export interface TalkSnapshot {
  lang: CommandLang;
  /** Последняя разобранная фраза: к ней относятся границы `unparsed`. */
  said: string;
  rows: readonly CommandRow[];
  questions: readonly CommandQuestion[];
  unparsed: readonly Fragment[];
  notice: Notice | null;
  /** Идёт разбор фразы или пересчёт карточки. */
  busy: 'text' | 'edit' | null;
  trouble: Trouble | null;
  /** Карточка открыта на правку: до «Готово» записывать нельзя. */
  editing: string | null;
  /** Фразу исправляют карандашом: прежние карточки недействительны. */
  rewriting: boolean;
  /** Окно вернулось из фона и ещё не сверилось с дневником. */
  outdated: boolean;
  /** Идёт запись голоса: карточки и «Записать» ждут. */
  listening: boolean;
  /** Сколько раз пришёл ответ: по смене окно переводит фокус. */
  answers: number;
}

interface Kept { rows: readonly CommandRow[]; questions: readonly CommandQuestion[] }

const TIMEOUT = 30_000;
const NOTHING: Kept = { rows: [], questions: [] };
const number = (id: string) => Number(id.slice(1));
export const byMention = (a: { id: string }, b: { id: string }) => number(a.id) - number(b.id);

function troubleOf(error: unknown): Trouble {
  if (!(error instanceof ApiError) || error.status >= 500) return { why: 'offline' };
  switch (error.status) {
    case 401: return { why: 'login' };
    case 403: return { why: 'forbidden' };
    case 404: return { why: 'closed' };
    case 429: return { why: 'rate', seconds: error.retryAfterSecs };
    default: return { why: 'invalid' };
  }
}

/** Что мешает записать черновик. `null` — можно. */
export type Blocker = 'busy' | 'rewriting' | 'editing' | 'outdated' | 'question' | 'fragment' | 'issue' | 'empty';

export function blocker(s: TalkSnapshot): Blocker | null {
  if (s.busy || s.listening) return 'busy';
  if (s.rewriting) return 'rewriting';
  if (s.editing) return 'editing';
  if (s.outdated) return 'outdated';
  if (s.questions.length) return 'question';
  if (s.unparsed.length) return 'fragment';
  if (s.rows.some((r) => r.included && r.issue != null)) return 'issue';
  return s.rows.some(savable) ? null : 'empty';
}

export const hasDraft = (s: TalkSnapshot) => s.rows.length + s.questions.length + s.unparsed.length > 0;

/**
 * Разговор об одном черновике. Живёт в памяти открытого окна, мимо React Query: текст и варианты не должны остаться в кешах. Ответ принимается,
 * только если он на последний запрос; после `close` не принимается никакой.
 */
export function createTalk(lang: CommandLang) {
  let snapshot: TalkSnapshot = { lang, said: '', rows: [], questions: [], unparsed: [], notice: null, busy: null, trouble: null, editing: null, rewriting: false, outdated: false, listening: false, answers: 0 };
  /** Черновик до последней фразы: от него разбирается исправленная карандашом. */
  let previous: Kept = NOTHING;
  /** Версия записи, которую человек видел и не оспорил: пока он не ответил на расхождение, API получает её, а не новую. */
  let seen = new Map<string, Pick<CommandRow, 'before' | 'updated_at'>>();
  let lastId = 0;
  let request: AbortController | null = null;
  let open = true;
  const listeners = new Set<() => void>();

  const set = (next: Partial<TalkSnapshot>) => {
    if (!open) return;
    snapshot = { ...snapshot, ...next };
    for (const listener of listeners) listener();
  };
  const patchRow = (id: string, next: Partial<CommandRow>) => set({ rows: snapshot.rows.map((r) => (r.id === id ? { ...r, ...next } : r)) });
  const settle = (row: CommandRow) => seen.set(row.id, { before: row.before, updated_at: row.updated_at });

  function draftOf({ rows, questions }: Kept): CommandDraft | undefined {
    if (!rows.length && !questions.length) return lastId ? { last_id: lastId } : undefined;
    const focus = [...questions].sort(byMention)[0]?.id ?? snapshot.editing;
    return { rows: rows.map((row) => ({ ...toDraftRow(row), ...seen.get(row.id) })), questions: questions.map(toDraftQuestion), focus, last_id: lastId };
  }

  function accept({ rows, questions, notice }: CommandPreview) {
    for (const row of rows) if (row.issue !== 'stale_entry') settle(row);
    lastId = Math.max(lastId, ...[...rows, ...questions].map((x) => number(x.id)));
    const editing = rows.some((r) => r.id === snapshot.editing) ? snapshot.editing : null;
    set({ rows, questions, notice: notice ?? null, busy: null, outdated: false, editing, answers: snapshot.answers + 1 });
  }

  /** Один запрос разбора. `false` — не удалось, отменён или уже не нужен. */
  async function ask(what: { text: string } | { edit: CommandEdit }, from: Kept): Promise<CommandPreview | null> {
    request?.abort();
    const mine = new AbortController();
    request = mine;
    set({ busy: 'text' in what ? 'text' : 'edit', trouble: null });
    const timer = setTimeout(() => mine.abort(), TIMEOUT);
    try {
      const { data } = await createSiteClient().POST('/v1/me/diary/commands/preview', { body: { lang: snapshot.lang, draft: draftOf(from), ...what }, signal: mine.signal });
      return request === mine && data ? data : null;
    } catch (error) {
      if (request === mine) set({ busy: null, trouble: troubleOf(error) });
      return null;
    } finally {
      clearTimeout(timer);
      if (request === mine) request = null;
    }
  }

  async function edit(change: CommandEdit, from: Kept = snapshot): Promise<boolean> {
    const found = await ask({ edit: change }, from);
    if (found) accept(found);
    return found != null;
  }

  const clear = () => {
    request?.abort();
    request = null;
    previous = NOTHING;
    seen = new Map();
    set({ said: '', rows: [], questions: [], unparsed: [], notice: null, busy: null, trouble: null, editing: null, rewriting: false, outdated: false });
  };

  return {
    subscribe: (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; },
    snapshot: () => snapshot,
    setLang: (next: CommandLang) => set({ lang: next }),

    /** Фраза целиком: новая команда, ответ, поправка или исправленная карандашом. */
    async say(text: string): Promise<boolean> {
      const from: Kept = snapshot.rewriting ? previous : { rows: snapshot.rows, questions: snapshot.questions };
      const found = await ask({ text }, from);
      if (!found) return false;
      previous = from;
      accept(found);
      set({ said: text, unparsed: found.unparsed, rewriting: false, editing: null });
      return true;
    },
    rewrite: (on: boolean) => set({ rewriting: on, editing: null, trouble: null }),

    edit: (change: CommandEdit) => edit(change),
    /** Ответ на «какой тайтл?»: намерение уходит выбранной строке, сам вопрос больше не нужен. */
    assign(question: CommandQuestion, rowId: string) {
      const intent = question.code === 'rating_target' ? { rating: question.value } : question.intent;
      return edit({ id: rowId, set: intent }, { rows: snapshot.rows, questions: snapshot.questions.filter((q) => q.id !== question.id) });
    },
    refresh: () => edit({ refresh: true }),
    listen: (on: boolean) => set({ listening: on }),
    open: (id: string | null) => set({ editing: id }),

    /** Крестик строки: дневник не трогает, вернуть можно. */
    exclude: (id: string) => { patchRow(id, { included: false }); if (snapshot.editing === id) set({ editing: null }); },
    /** «Вернуть»: с пересчётом, пока её не было, запись могла измениться. */
    include: (id: string) => edit({ refresh: true }, { rows: snapshot.rows.map((r) => (r.id === id ? { ...r, included: true } : r)), questions: snapshot.questions }),
    /** «Поставить 15»: новая версия записи подтверждена. */
    confirm(id: string) {
      const row = snapshot.rows.find((r) => r.id === id);
      if (row?.issue !== 'stale_entry') return;
      settle(row);
      patchRow(id, { issue: null });
    },
    dismiss: (id: string) => set({ questions: snapshot.questions.filter((q) => q.id !== id) }),
    skip: (fragment: Fragment) => set({ unparsed: snapshot.unparsed.filter((u) => u !== fragment) }),
    clear,

    /** «Записать»: отдаёт готовые строки и освобождает черновик. Второе нажатие ничего не получит. */
    take(): CommandRow[] {
      if (blocker(snapshot)) return [];
      const rows = snapshot.rows.filter(savable);
      clear();
      return rows;
    },
    /** «Исправить» после отказа API: строка возвращается в черновик и пересчитывается. */
    async restore(row: CommandRow) {
      set({ rows: [...snapshot.rows, row].sort(byMention), editing: row.id });
      settle(row);
      await edit({ refresh: true });
    },

    /** Вкладку свернули: разбор прерывается, ввод и черновик остаются. */
    pause() {
      if (!request) return;
      request.abort();
      request = null;
      set({ busy: null, trouble: { why: 'interrupted' } });
    },
    /** Вкладку вернули: черновик сверяется с дневником до записи. */
    async resume() {
      if (!snapshot.rows.length) return;
      set({ outdated: true });
      const interrupted = snapshot.trouble;
      if (await edit({ refresh: true }) && interrupted) set({ trouble: interrupted });
    },
    close() {
      open = false;
      listeners.clear();
      request?.abort();
      request = null;
    },
  };
}

export type Talk = ReturnType<typeof createTalk>;

/** Сколько строк уйдёт по «Записать». */
export const countToSave = (s: TalkSnapshot) => s.rows.filter(savable).length;
export const isSame = (row: CommandRow) => row.issue == null && !changes(row);
