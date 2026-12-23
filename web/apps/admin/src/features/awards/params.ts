import type { Rule } from './hooks';

export const KINDS = ['titles', 'franchise_complete', 'genre_completed', 'dropped_early', 'returned', 'planned_pile', 'mascot_favorite', 'awards'] as const;
/** Маскоты сервиса; имена — общий словарь (`mascots.*`). */
export const MASCOTS = ['aya', 'rei', 'yuki', 'kai'] as const;
export type Kind = (typeof KINDS)[number];

/** Выбранный тайтл: внешний id Shikimori (его хранит правило) и название для подписи. */
export interface PickedTitle { id: string; name: string | null }

/** Параметры правила в виде, удобном форме: у каждого вида свои поля, лишние пустые. */
export interface ParamsDraft {
  titles: PickedTitle[];
  franchise: { id: number; name: string } | null;
  all: boolean;
  genreId: string;
  genreNames: string;
  maxProgress: string;
  /** Чьим советам следовать; пусто — советам каждого из четырёх. */
  mascot: string;
  /** Коды наград, которые надо собрать, через запятую. */
  codes: string;
}

export const emptyParams: ParamsDraft = { titles: [], franchise: null, all: true, genreId: '', genreNames: '', maxProgress: '3', mascot: 'aya', codes: '' };

type Obj = Record<string, unknown>;

/** Читает параметры сохранённого правила; названия тайтлов и франшизы приходят от сервера рядом с правилом, без них (тайтл убран из каталога) name = null. */
export function readParams(rule: Pick<Rule, 'kind' | 'params'> & Partial<Pick<Rule, 'titles' | 'franchise'>>): ParamsDraft {
  const p = rule.params as Obj;
  const draft = { ...emptyParams };
  if (rule.kind === 'titles' && Array.isArray(p.ids)) draft.titles = p.ids.map((id) => ({ id: String(id), name: rule.titles?.find((x) => x.id === String(id))?.name ?? null }));
  if (rule.kind === 'franchise_complete') {
    draft.franchise = typeof p.franchise_id === 'number' ? { id: p.franchise_id, name: rule.franchise?.name ?? `Франшиза ${p.franchise_id}` } : null;
    draft.all = p.all === true;
  }
  if (rule.kind === 'genre_completed') {
    draft.genreId = String(p.shikimori_id ?? '');
    draft.genreNames = Array.isArray(p.names) ? p.names.join(', ') : '';
  }
  if (rule.kind === 'mascot_favorite') draft.mascot = typeof p.mascot === 'string' ? p.mascot : '';
  if (rule.kind === 'awards') draft.codes = Array.isArray(p.codes) ? p.codes.join(', ') : '';
  if (rule.kind === 'dropped_early') draft.maxProgress = String(p.max_progress ?? 3);
  return draft;
}

/** Параметры для API; `null` — форма заполнена не до конца. */
export function buildParams(kind: string, d: ParamsDraft): Obj | null {
  switch (kind) {
    case 'titles':
      return d.titles.length > 0 ? { ids: d.titles.map((t) => t.id) } : null;
    case 'franchise_complete':
      return d.franchise ? { franchise_id: d.franchise.id, all: d.all } : null;
    case 'genre_completed': {
      const id = Number(d.genreId);
      return Number.isInteger(id) && id > 0 ? { shikimori_id: id, names: d.genreNames.split(',').map((n) => n.trim()).filter(Boolean) } : null;
    }
    case 'dropped_early': {
      const n = Number(d.maxProgress);
      return d.maxProgress.trim() !== '' && Number.isInteger(n) && n >= 0 ? { max_progress: n } : null;
    }
    case 'mascot_favorite':
      return { mascot: d.mascot || null };
    case 'awards': {
      const codes = d.codes.split(',').map((c) => c.trim()).filter(Boolean);
      return codes.length > 0 ? { codes } : null;
    }
    case 'returned':
    case 'planned_pile':
      return {};
    default:
      return null;
  }
}
