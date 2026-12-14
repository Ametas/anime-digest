import type { components } from '@anime-hub/api/site';

export type MascotVoice = 'witty' | 'warm' | 'dramatic';
type Item = components['schemas']['Achievement'];

/** Закрытый секрет всегда использует общую реплику, даже если прогресс изменился. */
export function reactionKey(item: Item, voice: MascotVoice) {
  const cue = item.hidden ? 'hidden' : !item.unlocked ? 'pending'
    : item.secret ? `secret_${item.rarity}` : item.code;
  return [`awards.voice.${voice}.${cue}`, `awards.voice.${voice}.earned`];
}
