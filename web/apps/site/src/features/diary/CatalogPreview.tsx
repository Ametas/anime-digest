import { useTranslation } from '@anime-hub/i18n';
import { Button, Select } from '@anime-hub/ui';
import { useState } from 'react';
import { useAddToDiary, useSources } from '../search';
import { ShareTitle, TitleFriends } from '../friends';
import { mediaOf, wordsFor } from '../media';
import { FranchiseBlock } from './FranchiseBlock';
import { usePutTitleSource, useTitleCard } from './hooks';
import { TitleSheetSkeleton } from './SheetSkeleton';
import { COMMON_SOURCE } from './SourcePicker';
import { OpenPageLink } from './OpenPageLink';
import { ReadOn } from './ReadOn';
import { FactTiles, TitleMarkup } from './TitleFacts';
import { TitlePreview } from './TitlePreview';
import { UpcomingEpisodes } from './UpcomingEpisodes';
import { useOpenTitle } from './useOpenTitle';

/** Шторка тайтла, которого нет в дневнике (например, открыт из расписания): карточка каталога и «В дневник». После добавления шторка сама переходит к записи. */
export function CatalogPreview({ id }: { id: number }) {
  const { t } = useTranslation('site');
  const card = useTitleCard(id);
  const { openTitle } = useOpenTitle();
  const add = useAddToDiary();
  const putSource = usePutTitleSource();
  const sources = useSources().data?.sources ?? [];
  const [pick, setPick] = useState(COMMON_SOURCE);
  if (card.isPending) return <TitleSheetSkeleton />;
  if (card.isError) return <p role="alert">{t('diary.error')}</p>;
  const title = card.data.title;
  const total = title.manga ? title.manga.chapters_total : title.episodes_total;
  const kind = title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null;
  const meta = [kind, title.year, total != null ? t('diary.preview.episodes', { count: total, context: wordsFor(mediaOf(title)) }) : null].filter(Boolean).join(' · ');
  return (
    <TitlePreview below={<OpenPageLink title={title} />} seed={title.id} name={title.name} original={title.name_orig} poster={title.poster_url} meta={meta} genres={title.genres} description={title.description} credit={title.description_credit}>
      <FactTiles card={card.data} />
      {sources.length > 0 && !title.manga && (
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
      <ReadOn sources={title.adapted_from} onOpen={openTitle} />
      <TitleMarkup card={card.data} />
      <UpcomingEpisodes items={title.upcoming} />
      <FranchiseBlock id={title.franchise_id} currentId={title.id} />
      <TitleFriends titleId={id} />
      <ShareTitle titleId={id} />
    </TitlePreview>
  );
}
