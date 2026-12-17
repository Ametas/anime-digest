import { useTranslation } from '@anime-hub/i18n';
import { Button, Select, SkeletonRows } from '@anime-hub/ui';
import { useState } from 'react';
import { useAddToDiary, useSources } from '../search';
import { TitleFriends } from '../friends';
import { FranchiseBlock } from './FranchiseBlock';
import { usePutTitleSource, useTitleCard } from './hooks';
import { COMMON_SOURCE } from './SourcePicker';
import { OpenPageLink } from './OpenPageLink';
import { TitleFacts } from './TitleFacts';
import { TitlePreview } from './TitlePreview';
import { UpcomingEpisodes } from './UpcomingEpisodes';

/** Шторка тайтла, которого нет в дневнике (например, открыт из расписания): карточка каталога и «В дневник». После добавления шторка сама переходит к записи. */
export function CatalogPreview({ id }: { id: number }) {
  const { t } = useTranslation('site');
  const card = useTitleCard(id);
  const add = useAddToDiary();
  const putSource = usePutTitleSource();
  const sources = useSources().data?.sources ?? [];
  const [pick, setPick] = useState(COMMON_SOURCE);
  if (card.isPending) return <SkeletonRows rows={5} aria-label={t('diary.loading')} />;
  if (card.isError) return <p role="alert">{t('diary.error')}</p>;
  const title = card.data.title;
  const kind = title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null;
  const meta = [kind, title.year, title.episodes_total != null ? t('diary.preview.episodes', { count: title.episodes_total }) : null].filter(Boolean).join(' · ');
  return (
    <TitlePreview seed={title.id} name={title.name} original={title.name_orig} poster={title.poster_url} meta={meta} genres={title.genres} description={title.description}>
      <UpcomingEpisodes items={title.upcoming} />
      <TitleFacts card={card.data} />
      <OpenPageLink id={title.id} slug={title.slug} />
      {sources.length > 0 && (
        <Select
          label={t('diary.source.label')}
          options={[{ value: COMMON_SOURCE, label: t('diary.source.common') }, ...sources.map((s) => ({ value: s.code, label: s.name }))]}
          value={pick}
          onValueChange={setPick}
        />
      )}
      {/* источник данных выбирается при добавлении: сначала запись, затем выбор источника для неё */}
      <Button variant="fill" loading={add.isPending} onClick={() => add.mutate({ kind: 'title', id }, { onSuccess: () => { if (pick !== COMMON_SOURCE) putSource.mutate({ titleId: id, source: pick }); } })}>{t('diary.preview.add')}</Button>
      {add.isError && <p role="alert">{t('diary.error')}</p>}
      <FranchiseBlock id={title.franchise_id} currentId={title.id} />
      <TitleFriends titleId={id} />
    </TitlePreview>
  );
}
