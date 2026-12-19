import type { components } from '@anime-hub/api/site';

/** Маскот, чьим голосом звучат реплики наград: маскот дня из ответа API (тот же, что ведёт утренний выпуск в канале). */
export type Mascot = components['schemas']['Mascot'];
type Item = components['schemas']['Achievement'];

/** Закрытый секрет всегда использует общую реплику, даже если прогресс изменился. */
export function reactionKey(item: Item, mascot: Mascot) {
  const cue = item.hidden ? 'hidden' : !item.unlocked ? 'pending'
    : item.secret ? `secret_${item.rarity}` : item.code;
  return [`awards.lines.${mascot}.${cue}`, `awards.lines.${mascot}.earned`];
}

/** Своя реплика награды из конструктора (если админ написал её для этого маскота); иначе общая (`reactionKey`). */
export function customReply(item: Item, mascot: Mascot): string | null {
  return item.reveal?.replies?.[mascot] ?? null;
}
