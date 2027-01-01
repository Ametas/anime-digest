import type { components } from '@anime-hub/api/site';

export type VisitEvent = components['schemas']['VisitEvent'];
export type VisitBody = components['schemas']['VisitBody'];

/** Как часто отчитываемся о времени на открытой странице. */
export const REPORT_MS = 60_000;
/** Без движения дольше этого человек, скорее всего, отошёл: время не считаем. */
const IDLE_MS = 60_000;

/** Страница тайтла без слова в адресе (`/anime/7`) сразу меняет его на полный (`/anime/7-steins-gate`): это одно посещение, а не два. */
const pageOf = (path: string) => path.replace(/^(\/(?:anime|manga|character)\/\d+)-[^/]*$/, '$1');

/**
 * Считает, сколько страницу действительно смотрят: окно видно и человек что-то делал в последнюю минуту. Отчёт уходит на каждый переход, раз в минуту
 * и при уходе. Не знает ни про React, ни про браузер: время и отправку получает снаружи.
 */
export function createTracker(send: (events: VisitEvent[]) => void, now: () => number = Date.now) {
  let path: string | null = null;
  let since: number | null = null;
  let touched = 0;
  let spent = 0;

  const settle = () => {
    if (since === null) return;
    const end = Math.min(now(), touched + IDLE_MS);
    spent += Math.max(0, end - since);
    since = now();
  };
  const time = (): VisitEvent[] => {
    settle();
    const seconds = Math.floor(spent / 1000);
    if (path === null || seconds < 1) return [];
    spent -= seconds * 1000;
    return [{ kind: 'time', path, seconds }];
  };
  const report = () => {
    const events = time();
    if (events.length > 0) send(events);
  };

  const enter = (next: string) => {
    path = next;
    spent = 0;
    since = now();
    touched = now();
  };

  return {
    /** Страница уже посчитана прошлой загрузкой: считаем только время на ней. */
    resume: enter,
    open(next: string) {
      if (path !== null && pageOf(next) === pageOf(path)) {
        path = next;
        return;
      }
      const events = time();
      enter(next);
      send([...events, { kind: 'view', path: next }]);
    },
    /** Человек что-то сделал: после простоя отсчёт продолжается с этого места, сам простой в счёт не идёт. */
    touch() {
      settle();
      touched = now();
    },
    report,
    hide() {
      report();
      since = null;
    },
    show() {
      if (path === null || since !== null) return;
      since = now();
      touched = now();
    },
  };
}
