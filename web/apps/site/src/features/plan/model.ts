import type { components } from '@anime-hub/api/site';

export type FeatureState = components['schemas']['FeatureState'];
export type PlanFeature = components['schemas']['PlanFeature'];
export type PlanInfo = components['schemas']['PlanInfo'];

/** Значение фичи одним видом: клиент ничего не решает, только раскладывает то, что прислал API. */
export type FeatureValue =
  | { kind: 'off' }
  | { kind: 'on' }
  | { kind: 'unlimited' }
  | { kind: 'limit'; limit: number; used: number | null; period: string };

export function valueOf(f: Pick<PlanFeature, 'enabled' | 'kind' | 'limit' | 'period'> & { used?: number | null }): FeatureValue {
  if (!f.enabled) return { kind: 'off' };
  if (f.kind !== 'limit') return { kind: 'on' };
  if (f.limit === null || f.limit === undefined) return { kind: 'unlimited' };
  return { kind: 'limit', limit: f.limit, used: f.used ?? null, period: f.period };
}

/** Фичи, у которых есть что показать: выключенные флаги остаются (чтобы видеть, что даёт Pro), а служебные без описания — тоже. */
export function sortFeatures<T extends { key: string }>(features: readonly T[]): T[] {
  return [...features].sort((a, b) => a.key.localeCompare(b.key));
}
