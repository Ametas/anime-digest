import type { useTranslation } from '@anime-hub/i18n';
import type { Channel, Rubric } from './useEditorial';

type T = ReturnType<typeof useTranslation>['t'];

/** Утренний дайджест стоит в одном ряду с рубриками, хотя настройки и ручки у него свои. */
export const DIGEST = 'digest';
export type Code = Rubric | typeof DIGEST;

// Новый код рубрики без подписи не пройдёт проверку типов.
const LABELS: Record<Rubric, string> = {
  focus: 'editorial.rubrics.focus',
  details: 'editorial.rubrics.details',
  hidden: 'editorial.rubrics.hidden',
  thoughts: 'editorial.rubrics.thoughts',
  weekend: 'editorial.rubrics.weekend',
  binge: 'editorial.rubrics.binge',
  microscope: 'editorial.rubrics.microscope',
  recap: 'editorial.rubrics.recap',
  news: 'editorial.rubrics.news',
  note: 'editorial.rubrics.note',
  manga_after: 'editorial.rubrics.manga_after',
  manga_details: 'editorial.rubrics.manga_details',
  manga_hidden: 'editorial.rubrics.manga_hidden',
  manga_thoughts: 'editorial.rubrics.manga_thoughts',
  manga_weekend: 'editorial.rubrics.manga_weekend',
  manga_microscope: 'editorial.rubrics.manga_microscope',
  manga_recap: 'editorial.rubrics.manga_recap',
  manga_news: 'editorial.rubrics.manga_news',
  manga_chapters: 'editorial.rubrics.manga_chapters',
  manga_note: 'editorial.rubrics.manga_note',
};

/** Канал рубрики. Дайджест (без рубрики) выходит в канале аниме. */
export const channelOf = (code?: string | null): Channel => (code?.startsWith('manga_') ? 'manga' : 'anime');

/** С чего открывается канал. */
export const START: Record<Channel, Rubric> = { anime: 'binge', manga: 'manga_chapters' };

/** Название рубрики; без кода — утренний дайджест: в общей истории рубрики у него нет. */
export const rubricLabel = (t: T, code?: Code | null) => t(!code || code === DIGEST ? 'editorial.posts.digest' : LABELS[code]);

/** Все рубрики обоих каналов с подписями, дайджест первым. */
export const rubricOptions = (t: T): { value: Code; label: string; channel: Channel }[] =>
  [DIGEST, ...(Object.keys(LABELS) as Rubric[])].map((value) => ({ value: value as Code, label: rubricLabel(t, value as Code), channel: channelOf(value) }));

/** Адрес рубрики в админке. */
export const rubricPath = (code: Code, tab?: 'topics' | 'how' | 'posts') =>
  `/channel/rubrics?${new URLSearchParams({ ...(channelOf(code) === 'manga' ? { ch: 'manga' } : {}), r: code, ...(tab ? { tab } : {}) })}`;
