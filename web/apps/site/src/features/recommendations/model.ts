import type { components } from '@anime-hub/api/site';

export type Recommendation = components['schemas']['Recommendation'];
export type Facets = components['schemas']['Facets'];
export type TagOption = components['schemas']['TagOption'];
export type Taste = components['schemas']['TasteSummary'];
export type Mood = components['schemas']['Mood'];
export type AiStatus = components['schemas']['AiStatus'];
export type AiAsk = components['schemas']['AiAsk'];
export type AiReply = components['schemas']['AiReply'];
export type Persona = components['schemas']['Mascot'];
export type TitleBrief = components['schemas']['TitleBrief'];

/** Сообщение ленты чата: вопрос пользователя или ответ маскота с найденными в каталоге тайтлами. */
export interface ChatMessage {
  id: number;
  role: 'user' | 'assistant';
  text: string;
  picks?: TitleBrief[];
  persona?: Persona;
  /** Подпись ответа: без неё API не примет его в историю. */
  seal?: string | null;
  /** Вопрос не по теме: вместо ответа отказ. */
  refused?: boolean;
}

/** История для вопроса: последние пары «вопрос — ответ» в пределах `max` сообщений. Отказы и вопросы без ответа в неё не входят. */
export function chatHistory(messages: ChatMessage[], max: number): NonNullable<AiAsk['history']> {
  const pairs = messages.flatMap((answer, i) => {
    const question = messages[i - 1];
    if (answer.role !== 'assistant' || !answer.seal || question?.role !== 'user') return [];
    return [[{ role: question.role, text: question.text }, { role: answer.role, text: answer.text, seal: answer.seal }]];
  });
  return pairs.slice(-Math.floor(max / 2)).flat();
}

/** Положение шкалы тона «как обычно». */
export const NEUTRAL = 'neutral';

/** Сколько карточек грузим за раз (API отдаёт до 50, смещение до 500). */
export const PAGE = 20;
export const MAX_OFFSET = 500;

/** Выбранные фильтры. Год — пустая строка «любой»; побочные истории `null` — как в настройке дневника. */
export interface Filters {
  yearFrom: string;
  yearTo: string;
  kinds: string[];
  genres: number[];
  /** Теги каталога: нужные, исключённые и диапазон уровня («низкий» — 0–1, «высокий» — 2–3) по ключу тега. */
  tags: string[];
  tagsNot: string[];
  levels: Record<string, 'low' | 'high'>;
  /** Тон («полегче» или «помрачнее»; `NEUTRAL` — как обычно) и независимые настроения: сдвигают порядок по тегам-уровням, выдачу не сужают. */
  tone: Mood | typeof NEUTRAL;
  moods: Mood[];
  side: boolean | null;
  prequels: boolean;
  planned: boolean;
}

export const EMPTY: Filters = { yearFrom: '', yearTo: '', kinds: [], genres: [], tags: [], tagsNot: [], levels: {}, tone: NEUTRAL, moods: [], side: null, prequels: true, planned: true };

/** Параметры запроса: списки через запятую, пустое не передаётся. `side` — уже с учётом настройки дневника. */
export function toQuery(f: Filters, side: boolean) {
  return {
    year_from: f.yearFrom ? Number(f.yearFrom) : undefined,
    year_to: f.yearTo ? Number(f.yearTo) : undefined,
    kinds: f.kinds.length ? f.kinds.join(',') : undefined,
    genres: f.genres.length ? f.genres.join(',') : undefined,
    tags: f.tags.length ? f.tags.join(',') : undefined,
    tags_not: f.tagsNot.length ? f.tagsNot.join(',') : undefined,
    levels: levelsParam(f.levels),
    moods: moodsParam(f),
    include_side: side,
    include_prequels: f.prequels,
    include_planned: f.planned,
  };
}

/** Диапазоны уровней для запроса: `fanservice:2-3,darkness:0-1`. */
const levelsParam = (levels: Filters['levels']) => {
  const parts = Object.entries(levels).map(([tag, v]) => `${tag}:${v === 'low' ? '0-1' : '2-3'}`);
  return parts.length ? parts.join(',') : undefined;
};

/** Тон и настроения для запроса одним списком: `light,romance`; пусто не передаётся. */
const moodsParam = (f: Filters) => {
  const all = [...(f.tone === NEUTRAL ? [] : [f.tone]), ...f.moods];
  return all.length ? all.join(',') : undefined;
};

/** Задан ли хотя бы один фильтр по тегам. */
export const tagged = (f: Filters) => f.tags.length > 0 || f.tagsNot.length > 0 || Object.keys(f.levels).length > 0;

/** Фильтры, которые можно ослабить, когда подходящее закончилось: год, вид, жанры, теги (переключатели правил — отдельно). */
export const narrowed = (f: Filters) => f.yearFrom !== '' || f.yearTo !== '' || f.kinds.length > 0 || f.genres.length > 0 || tagged(f);

/** Снять всё, что сужает выдачу. */
export const NO_LIMITS: Partial<Filters> = { yearFrom: '', yearTo: '', kinds: [], genres: [], tags: [], tagsNot: [], levels: {} };

/** Включить или выключить значение в списке. */
export const toggled = <T>(list: readonly T[], v: T): T[] => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);

/** Уровни без условия на тег `key`. */
export const withoutLevel = (levels: Filters['levels'], key: string): Filters['levels'] => Object.fromEntries(Object.entries(levels).filter(([k]) => k !== key));

/** Годы от новых к старым для списков «от» и «до». */
export function years(facets: Facets | undefined): number[] {
  if (facets?.year_min == null || facets.year_max == null) return [];
  return Array.from({ length: facets.year_max - facets.year_min + 1 }, (_, i) => facets.year_max! - i);
}
