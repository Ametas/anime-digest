import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState, Skeleton, SkeletonList } from '@anime-hub/ui';
import { Link } from 'react-router';
import { DiaryItems } from './DiaryItems';
import { type Media, withMedia, wordsFor } from '../media';
import cards from './cards.module.css';
import { useImportSheet } from '../import';
import { useRows, useSummary } from './hooks';
import type { ListView, ViewMode } from './model';

interface Props {
  media?: Media;
  view: ListView;
  mode: ViewMode;
  grouped: boolean;
}

/** Пусто: найти тайтл, а если в дневнике ещё ничего нет — перенести готовый список. */
function Empty({ media }: { media: Media }) {
  const { t } = useTranslation('site');
  const { search } = useImportSheet();
  const fresh = useSummary(media).data?.total === 0;
  return (
    <EmptyState title={t('diary.empty.title')} action={<><Button asChild variant="fill"><Link to={withMedia('/search', media)}>{t('diary.empty.action', { context: wordsFor(media) })}</Link></Button>{fresh && <Button asChild><Link to={{ search }}>{t('import.title')}</Link></Button>}</>}>
      {t('diary.empty.hint')}
    </EmptyState>
  );
}

/** Заглушка списка: те же обложки (или строки), что будут после загрузки, чтобы страница не прыгала. */
export function ListSkeleton({ mode, label }: { mode: ViewMode; label?: string }) {
  if (mode === 'list') return <SkeletonList rows={6} thumb="cover" trailing aria-label={label} />;
  return (
    <ul className={cards.grid} role={label ? 'status' : undefined} aria-label={label}>
      {Array.from({ length: 8 }, (_, i) => (
        <li key={i} className={cards.card}>
          <Skeleton shape="cover" />
          <Skeleton width="80%" height="14px" />
          <Skeleton width="100%" height="6px" />
        </li>
      ))}
    </ul>
  );
}

/** Список постранично («Показать ещё» ведёт по курсору API): обложками или строками, с франшизами или без. */
export function DiaryList({ media = 'anime', view, mode, grouped }: Props) {
  const { t } = useTranslation('site');
  const list = useRows(view, grouped, media);
  if (list.isPending) return <ListSkeleton mode={mode} label={t('diary.loading')} />;
  // сбой фонового обновления не стирает показанный список: ошибка только там, где показать нечего
  if (list.isError && !list.data) return <p role="alert">{t('diary.error')}</p>;
  const items = list.data.pages.flatMap((p) => p.items);
  if (items.length === 0) return <Empty media={media} />;
  return (
    <>
      <DiaryItems key={`${view.status ?? 'all'}:${mode}:${grouped}`} items={items} view={view} mode={mode} />
      {list.hasNextPage && (
        <Button loading={list.isFetchingNextPage} onClick={() => void list.fetchNextPage()}>
          {t('diary.more')}
        </Button>
      )}
    </>
  );
}
