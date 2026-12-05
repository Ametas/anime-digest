import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { useAddToDiary } from '../search';
import { useTitleCard } from './hooks';
import { TitlePreview } from './TitlePreview';

/** Шторка тайтла, которого нет в дневнике (например, открыт из расписания): карточка каталога и «В дневник». После добавления шторка сама переходит к записи. */
export function CatalogPreview({ id }: { id: number }) {
  const { t } = useTranslation('site');
  const card = useTitleCard(id);
  const add = useAddToDiary();
  if (card.isPending) return <p role="status">{t('diary.loading')}</p>;
  if (card.isError) return <p role="alert">{t('diary.error')}</p>;
  const title = card.data.title;
  const kind = title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null;
  const meta = [kind, title.year, title.episodes_total != null ? t('diary.preview.episodes', { count: title.episodes_total }) : null].filter(Boolean).join(' · ');
  return (
    <TitlePreview seed={title.id} name={title.name} original={title.name_orig} poster={title.poster_url} meta={meta} genres={title.genres} description={title.description}>
      <Button variant="fill" loading={add.isPending} onClick={() => add.mutate({ kind: 'title', id })}>{t('diary.preview.add')}</Button>
      {add.isError && <p role="alert">{t('diary.error')}</p>}
    </TitlePreview>
  );
}
