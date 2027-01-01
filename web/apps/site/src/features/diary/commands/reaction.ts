import type { Saver, SaveSnapshot } from './saver';
import type { Talk } from './talk';

/** Повод для реплики маскота: тишина вместо слов или высоко оценённый финал. */
export type Reason = 'silence' | 'high_finish';

/** С какой оценки досмотренный сезон — повод порадоваться. */
const HIGH = 9;

/** Весь набор записан без ошибок, и в нём есть только что досмотренный сезон с высокой оценкой. */
function highFinish({ rows, busy }: SaveSnapshot) {
  return !busy && rows.every(({ state }) => state.kind === 'saved' || state.kind === 'same')
    && rows.some(({ state }) => state.kind === 'saved' && state.entry.completed_now === true && (state.entry.rating ?? 0) >= HIGH);
}

/** Реакция маскота: одна за открытие окна, по первому поводу. Уходит вместе с тем, к чему относилась. */
export function createReaction(talk: Talk, saver: Saver) {
  let snapshot: Reason | null = null;
  let spent = false;
  const listeners = new Set<() => void>();
  const set = (next: Reason | null) => {
    if (next === snapshot) return;
    snapshot = next;
    for (const listener of listeners) listener();
  };
  const react = (reason: Reason) => {
    if (spent) return;
    spent = true;
    set(reason);
  };
  const stops = [
    talk.subscribe(() => {
      const { listening, busy } = talk.snapshot();
      if (snapshot === 'silence' && (listening || busy)) set(null);
    }),
    saver.subscribe(() => {
      const saving = saver.snapshot();
      if (highFinish(saving)) react('high_finish');
      else if (snapshot === 'high_finish') set(null);
    }),
  ];
  return {
    subscribe: (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; },
    snapshot: () => snapshot,
    /** Распознавание ответило, но слов в записи нет. */
    silent: () => react('silence'),
    close() { listeners.clear(); for (const stop of stops) stop(); },
  };
}
