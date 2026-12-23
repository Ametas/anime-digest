import type { ModelPrice } from './hooks';

/** Цены модели, как их набирают в форме. */
export interface PriceDraft {
  input: string;
  output: string;
  cache: string;
}
export const EMPTY: PriceDraft = { input: '', output: '', cache: '' };

/** ID моделей из текста: через запятую или с новой строки. Повторы оставляем: о них скажет проверка API. */
export const listModels = (text: string) => text.split(/[,\n]/).map((m) => m.trim()).filter(Boolean);

export const filled = (d?: PriceDraft) => !!d && [d.input, d.output, d.cache].some((v) => v.trim() !== '');

export function toDrafts(prices: Record<string, ModelPrice> = {}): Record<string, PriceDraft> {
  const text = (v?: number | null) => (v == null ? '' : String(v));
  return Object.fromEntries(Object.entries(prices).map(([model, p]) => [model, { input: text(p.input), output: text(p.output), cache: text(p.cache_read) }]));
}

/** Цены для API; `null` — где-то не число или заполнена только часть. Запятая в дробях допустима. */
export function parsePrices(models: string[], drafts: Record<string, PriceDraft>): Record<string, ModelPrice> | null {
  const out: Record<string, ModelPrice> = {};
  for (const model of models) {
    const draft = drafts[model];
    if (!draft || !filled(draft)) continue;
    const number = (v: string) => (v.trim() === '' ? NaN : Number(v.trim().replace(',', '.')));
    const input = number(draft.input);
    const output = number(draft.output);
    const cache = draft.cache.trim() === '' ? null : number(draft.cache);
    if (![input, output, cache ?? 0].every((v) => Number.isFinite(v) && v >= 0)) return null;
    out[model] = { input, output, cache_read: cache };
  }
  return out;
}
