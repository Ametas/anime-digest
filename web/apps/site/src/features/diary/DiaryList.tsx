import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState } from '@anime-hub/ui';
import { Link } from 'react-router';
import { EntryCard } from './EntryCard';
import { EntryRow } from './EntryRow';
import { FranchiseCard } from './FranchiseCard';
import { FranchiseRow } from './FranchiseRow';
import { useRows } from './hooks';
import { type ListView, rowKey, type ViewMode } from './model';
import cards from './cards.module.css';
import rows from './DiaryList.module.css';

interface Props {
  view: ListView;
  mode: ViewMode;
  grouped: boolean;
}

/** Список постранично («Показать ещё» ведёт по курсору API): обложками или строками, с франшизами или без. */
export function DiaryList({ view, mode, grouped }: Props) {
  const { t } = useTranslation('site');
  const list = useRows(view, grouped);
  if (list.isPending) return <p role="status">{t('diary.loading')}</p>;
  if (list.isError) return <p role="alert">{t('diary.error')}</p>;
  const items = list.data.pages.flatMap((p) => p.items);
  if (items.length === 0) {
    return (
      <EmptyState title={t('diary.empty.title')} action={<Button asChild variant="fill"><Link to="/search">{t('diary.empty.action')}</Link></Button>}>
        {t('diary.empty.hint')}
      </EmptyState>
    );
  }
  const covers = mode === 'covers';
  return (
    <>
      <ul className={covers ? cards.grid : rows.list}>
        {items.map((item) => {
          const key = rowKey(item);
          if (item.franchise) return covers ? <FranchiseCard key={key} franchise={item.franchise} /> : <FranchiseRow key={key} franchise={item.franchise} />;
          if (!item.entry) return null;
          return covers ? <EntryCard key={key} entry={item.entry} /> : <EntryRow key={key} entry={item.entry} showStatus={view.status == null} />;
        })}
      </ul>
      {list.hasNextPage && (
        <Button loading={list.isFetchingNextPage} onClick={() => void list.fetchNextPage()}>
          {t('diary.more')}
        </Button>
      )}
    </>
  );
}
