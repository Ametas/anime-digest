import type { components } from '@anime-hub/api/site';

/** Маскот, чьим голосом звучат реплики наград: маскот дня из ответа API (тот же, что ведёт утренний выпуск в канале), у «Любимца маскота» — он сам. */
export type Mascot = components['schemas']['Mascot'];
type Item = components['schemas']['Achievement'];

/** Закрытый секрет всегда использует общую реплику, даже если прогресс изменился. */
export function reactionKey(item: Item, mascot: Mascot) {
  const cue = item.hidden ? 'hidden' : !item.unlocked ? (item.metric === 'followed_advice' ? 'favorite_pending' : 'pending')
    : item.secret ? `secret_${item.rarity}` : item.code;
  return [`awards.lines.${mascot}.${cue}`, `awards.lines.${mascot}.earned`];
}

/** Своя реплика награды из конструктора (если админ написал её для этого маскота); иначе общая (`reactionKey`). Админ пишет по-русски, поэтому на другом языке звучит общая. */
export function customReply(item: Item, mascot: Mascot, language: string): string | null {
  return language === 'ru' ? (item.reveal?.replies?.[mascot] ?? null) : null;
}
