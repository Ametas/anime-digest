import type { components } from '@anime-hub/api/site';
import type { useTranslation } from '@anime-hub/i18n';

type Place = components['schemas']['SeasonPlace'];
type T = ReturnType<typeof useTranslation<'site'>>['t'];

/** Место в манхве, где главы считают внутри сезонов: «сезон 2 с начала», «сезон 2, глава 111». Пролог — нулевая глава. */
export const seasonPlace = (t: T, { season, chapter }: Place) =>
  chapter <= 1 ? t('diary.readOn.place.season', { season }) : t('diary.readOn.place.chapter', { season, chapter });
