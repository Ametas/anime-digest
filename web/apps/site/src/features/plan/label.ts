import type { TFunction } from 'i18next';

/** Подпись фичи: перевод по ключу, иначе описание из API, иначе сам ключ (новая фича не ломает страницу). */
export function featureLabel(t: TFunction, f: { key: string; description?: string | null }): string {
  return t(`plan.feature.${f.key}`, { defaultValue: f.description || f.key });
}
