import type { TFunction } from 'i18next';

/** Подпись фичи: перевод по ключу, иначе описание из API, иначе сам ключ (новая фича не ломает страницу). */
export function featureLabel(t: TFunction, f: { key: string; description?: string | null }): string {
  return t(`plan.feature.${f.key}`, { defaultValue: f.description || f.key });
}

/** Цена тарифа строкой: «Бесплатно» или «300 звёзд · 30 дней». Одно место для сравнения и карточек. */
export function planPrice(t: TFunction, p: { price_stars: number; period_days?: number | null }): string {
  if (p.price_stars === 0) return t('plan.free');
  return `${t('plan.price', { count: p.price_stars })} · ${p.period_days ? t('plan.days', { count: p.period_days }) : t('plan.forever')}`;
}
