import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { EntryRow } from './EntryRow';
import { FranchiseRow } from './FranchiseRow';
import { useGroups } from './hooks';
import { type ListView, rowKey } from './model';
import styles from './DiaryList.module.css';

/** Список по франшизам постранично («Показать ещё» ведёт по курсору API). */
export function DiaryList({ view }: { view: ListView }) {
  const { t } = useTranslation('site');
  const groups = useGroups(view);
  if (groups.isPending) return <p role="status">{t('diary.loading')}</p>;
  if (groups.isError) return <p role="alert">{t('diary.error')}</p>;
  const items = groups.data.pages.flatMap((p) => p.items);
  if (items.length === 0) return <p>{t('diary.empty')}</p>;
  return (
    <>
      <ul className={styles.list}>
        {items.map((item) =>
          item.franchise ? (
            <FranchiseRow key={rowKey(item)} franchise={item.franchise} />
          ) : item.entry ? (
            <EntryRow key={rowKey(item)} entry={item.entry} showStatus={view.status == null} />
          ) : null,
        )}
      </ul>
      {groups.hasNextPage && (
        <Button loading={groups.isFetchingNextPage} onClick={() => void groups.fetchNextPage()}>
          {t('diary.more')}
        </Button>
      )}
    </>
  );
}
