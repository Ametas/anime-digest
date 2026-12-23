import type { components } from '@anime-hub/api/site';
import { useFormat, useTranslation } from '@anime-hub/i18n';

type Title = Pick<components['schemas']['TitleBrief'], 'kind' | 'year' | 'score'>;

/** Пояснение к тайтлу одной строкой: «ТВ · 2023 · оценка 8,4»; неизвестное пропускается. */
export function useTitleMeta(): (title: Title) => string {
  const { t } = useTranslation('site');
  const { number } = useFormat();
  return (title) => [
    title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null,
    title.year,
    title.score != null && t('home.blocks.score', { value: number(Number(title.score.toFixed(1))) }),
  ].filter(Boolean).join(' · ');
}
