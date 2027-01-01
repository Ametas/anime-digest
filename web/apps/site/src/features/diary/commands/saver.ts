import type { QueryClient } from '@tanstack/react-query';
import { type CommandRow, savable } from './model';
import { checkRow, type Outcome, saveRow, type SaveState, type Stop } from './saveRow';

export interface SavedRow { row: CommandRow; state: SaveState }

export interface SaveSnapshot {
  rows: readonly SavedRow[];
  /** Идёт отправка: кнопка «Записать» закрыта. */
  busy: boolean;
  /** Почему очередь стоит, хотя строки ещё ждут. */
  stop: Stop | null;
}

const EMPTY: SaveSnapshot = { rows: [], busy: false, stop: null };

const DONE: ReadonlySet<SaveState['kind']> = new Set(['saved', 'same', 'skipped']);
/** Строка ещё ждёт отправки или решения человека. */
export const unresolved = ({ state }: SavedRow) => !DONE.has(state.kind);

const REPEATABLE: ReadonlySet<string> = new Set(['limit', 'rate', 'conflict']);

/**
 * Сохранение подтверждённого набора: по одной строке, в порядке упоминания. Живёт столько же, сколько открытое окно, ничего не повторяет
 * само и после `close` не начинает новых запросов (отправленный может завершиться и обновит обычные кеши дневника).
 */
export function createSaver(client: QueryClient) {
  let snapshot = EMPTY;
  let open = true;
  let paused = false;
  /** Лимит тарифа исчерпан: новые записи ждут решения человека, изменения продолжаются. */
  let full: Extract<SaveState, { kind: 'failed' }> | null = null;
  const listeners = new Set<() => void>();

  const set = (next: Partial<SaveSnapshot>) => {
    if (!open) return;
    snapshot = { ...snapshot, ...next };
    for (const listener of listeners) listener();
  };
  const put = (id: string, next: SavedRow) => set({ rows: snapshot.rows.map((r) => (r.row.id === id ? next : r)) });
  const find = (id: string) => snapshot.rows.find((r) => r.row.id === id);
  const active = () => open && !paused;
  /** Сессии или доступа больше нет: этот набор не досылаем и после входа. */
  const over = () => snapshot.stop === 'login' || snapshot.stop === 'blocked';

  function accept(id: string, { row, state, stop }: Outcome) {
    put(id, { row: { ...row, id }, state });
    if (state.kind === 'failed' && state.why === 'limit') full = state;
    if (stop) set({ stop });
  }

  async function drain() {
    if (snapshot.busy || over()) return;
    set({ busy: true, stop: null });
    while (active() && !snapshot.stop) {
      const next = snapshot.rows.find((r) => r.state.kind === 'waiting');
      if (!next) break;
      const { row } = next;
      if (full && row.action !== 'patch') {
        put(row.id, { row, state: full });
        continue;
      }
      put(row.id, { row, state: { kind: 'saving' } });
      accept(row.id, await saveRow(client, row, active));
    }
    const waits = snapshot.rows.some((r) => r.state.kind === 'waiting');
    set({ busy: false, stop: snapshot.stop ?? (paused && waits ? 'paused' : null) });
  }

  /** Снова в очередь: только по нажатию человека. */
  function again(id: string, allowed: (state: SaveState) => boolean) {
    const found = find(id);
    if (!found || over() || !allowed(found.state)) return;
    if (found.row.action !== 'patch') full = null;
    put(id, { row: found.row, state: { kind: 'waiting' } });
    paused = false;
    void drain();
  }

  return {
    subscribe: (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; },
    snapshot: () => snapshot,
    /** «Записать N тайтлов»: добавляет строки к уже показанным итогам. Повторное нажатие во время отправки ничего не делает. */
    save(rows: readonly CommandRow[]) {
      if (snapshot.busy) return;
      full = null;
      paused = false;
      const fresh = rows.filter(savable);
      const ids = new Set(fresh.map((row) => row.id));
      set({ stop: null, rows: [...snapshot.rows.filter((r) => !ids.has(r.row.id)), ...fresh.map((row): SavedRow => ({ row, state: { kind: 'waiting' } }))] });
      void drain();
    },
    /** «Продолжить» после паузы, ожидания лимита запросов или потери сети. */
    resume() { paused = false; void drain(); },
    /** «Поставить 15»: подтверждает пересчитанную строку. */
    confirm: (id: string) => again(id, (s) => s.kind === 'changed'),
    /** «Повторить»: только там, где то же тело может пройти. Пока исход неизвестен, доступна лишь сверка. */
    retry: (id: string) => again(id, (s) => s.kind === 'ready' || (s.kind === 'failed' && REPEATABLE.has(s.why))),
    /** «Оставить 13» или отказ от строки, которая не сохранилась. */
    skip(id: string) {
      const found = find(id);
      if (found && found.state.kind !== 'saving' && unresolved(found)) put(id, { row: found.row, state: { kind: 'skipped' } });
    },
    /** «Отбросить остальное»: всё, что не сохранилось и не отправляется сейчас. */
    drop() {
      set({ stop: null, rows: snapshot.rows.map((r) => (unresolved(r) && r.state.kind !== 'saving' ? { row: r.row, state: { kind: 'skipped' } } : r)) });
    },
    /** Убрать показанные итоги: началась новая команда или строка вернулась в черновик. */
    forget(id?: string) { set({ rows: id == null ? [] : snapshot.rows.filter((r) => r.row.id !== id) }); },
    /** «Проверить» после потерянного ответа. */
    async check(id: string) {
      const found = find(id);
      if (!found || snapshot.busy || found.state.kind !== 'failed' || found.state.why !== 'unclear') return;
      set({ busy: true });
      accept(id, await checkRow(client, found.row));
      set({ busy: false });
    },
    /** Вкладку свернули: текущая строка дойдёт, следующая начнётся только по кнопке. */
    pause() { if (snapshot.busy) paused = true; },
    close() { open = false; listeners.clear(); },
  };
}

export type Saver = ReturnType<typeof createSaver>;
