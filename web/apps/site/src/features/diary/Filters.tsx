import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Chip, Segmented, Select } from '@anime-hub/ui';
import type { Media } from '../media';
import { useFacets } from './hooks';
import { ALL, type ListView, SORTS } from './model';

interface Props {
  media?: Media;
  view: ListView;
  onChange: (view: ListView) => void;
}

/** «Уведомления» (только тайтлы с включёнными уведомлениями), сортировка и жанр. Жанры и их счётчики считает API с учётом выбранной вкладки; «Все жанры» — вся вкладка. */
export function Filters({ media = 'anime', view, onChange }: Props) {
  const { t } = useTranslation('site');
  const { number } = useFormat();
  const facets = useFacets(view.status ?? null, view.genre_id ?? null, media);
  const genres = [
    { value: ALL, label: t('diary.allGenres', { count: number(facets.data?.total ?? 0) }) },
    ...(facets.data?.genres ?? []).map((g) => ({ value: String(g.id), label: `${g.name} (${number(g.count)})` })),
  ];
  return (
    <>
      <Select
        label={t('diary.genre')}
        options={genres}
        value={view.genre_id == null ? ALL : String(view.genre_id)}
        onValueChange={(v) => onChange({ ...view, genre_id: v === ALL ? null : Number(v) })}
      />
      {media === 'anime' && <Chip pressed={view.tracked === true} onPressedChange={(tracked) => onChange({ ...view, tracked })}>{t('diary.tracked')}</Chip>}
      <Segmented
        aria-label={t('diary.sort.label')}
        value={view.sort}
        onValueChange={(sort) => onChange({ ...view, sort })}
        options={SORTS.map((s) => ({ value: s, label: t(`diary.sort.${s}`) }))}
      />
    </>
  );
}
