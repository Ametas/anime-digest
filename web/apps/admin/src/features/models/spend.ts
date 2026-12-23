import type { LlmSpend, LlmUsage } from './hooks';

export type Grouping = 'key' | 'model' | 'purpose';
export interface SpendRow {
  key: string;
  /** Подключение, модель или код назначения. */
  name: string;
  tail?: string;
  /** Строка модели внутри ключа. */
  nested?: boolean;
  spend: LlmSpend;
}

const NONE: LlmSpend = { requests: 0, failures: 0, input: 0, output: 0, cache_read: 0, cache_write: 0, cost: 0, unpriced: 0 };
const add = (a: LlmSpend, b: LlmSpend) => Object.fromEntries((Object.keys(NONE) as (keyof LlmSpend)[]).map((k) => [k, a[k] + b[k]])) as unknown as LlmSpend;
const tokens = (s: LlmSpend) => s.input + s.output;
const byCost = (a: SpendRow, b: SpendRow) => b.spend.cost - a.spend.cost || tokens(b.spend) - tokens(a.spend);

/** Название модели у поставщика: id в базе начинается с имени подключения. */
export const bareModel = (connection: string, model: string) => (model.startsWith(`${connection}:`) ? model.slice(connection.length + 1) : model);

/** Строки таблицы расходов. По ключам: итог ключа и его модели; по моделям: одна модель складывается по всем подключениям. */
export function spendRows(usage: LlmUsage, by: Grouping): SpendRow[] {
  if (by === 'purpose') return usage.purposes.map((p) => ({ key: p.purpose, name: p.purpose, spend: p.spend }));
  const groups = new Map<string, SpendRow & { models: SpendRow[] }>();
  for (const m of usage.models) {
    const model = bareModel(m.connection, m.model);
    const key = by === 'key' ? `${m.connection}/${m.key_tail}` : model;
    const group = groups.get(key) ?? { key, name: by === 'key' ? m.connection : model, tail: by === 'key' ? m.key_tail : undefined, spend: NONE, models: [] };
    group.spend = add(group.spend, m.spend);
    group.models.push({ key: `${key}/${model}`, name: model, nested: true, spend: m.spend });
    groups.set(key, group);
  }
  return [...groups.values()].sort(byCost).flatMap(({ models, ...row }) => (by === 'key' ? [row, ...models.sort(byCost)] : [row]));
}

const MAX_COLUMNS = 7;

/** Расход для графика: период целиком, не больше семи столбиков (столько читается на телефоне). Столбик — `size` дней, подписан первым из них. */
export function costBuckets(days: LlmUsage['by_day']): { size: number; items: { day: string; cost: number }[] } {
  const size = Math.max(1, Math.ceil(days.length / MAX_COLUMNS));
  const items: { day: string; cost: number }[] = [];
  // считаем от сегодняшнего дня назад: неполным может быть только самый старый столбик
  for (let end = days.length; end > 0; end -= size) {
    const part = days.slice(Math.max(0, end - size), end);
    items.unshift({ day: part[0]!.day, cost: part.reduce((sum, d) => sum + d.spend.cost, 0) });
  }
  return { size, items };
}
