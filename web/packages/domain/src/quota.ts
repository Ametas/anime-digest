/** Окраска полосы лимита: подсказка пользователю, а не защита (решает API). */
export type QuotaTone = 'normal' | 'warn' | 'bad';

/** Доля использованного лимита в процентах, 0–100. Нет лимита (`null`) — полоса пустая. */
export function quotaPercent(used: number, limit: number | null): number {
  if (limit === null || limit <= 0) return 0;
  return Math.min(100, Math.round((used / limit) * 100));
}

/** Предупреждаем с 90%, краснеем при исчерпании. */
export function quotaTone(used: number, limit: number | null): QuotaTone {
  if (limit === null || limit <= 0) return 'normal';
  if (used >= limit) return 'bad';
  return quotaPercent(used, limit) >= 90 ? 'warn' : 'normal';
}
