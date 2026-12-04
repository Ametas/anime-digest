import { useTranslation } from '@anime-hub/i18n';
import { DiaryList } from './DiaryList';
import { Filters } from './Filters';
import { useListView, useSaveListView, useSummary } from './hooks';
import { StatusTabs } from './StatusTabs';
import styles from './DiaryScreen.module.css';

/** Экран дневника: вкладки, фильтры, список. Лимит тарифа берётся из API; клиент сам ничего не ограничивает. */
export function DiaryScreen() {
  const { t } = useTranslation('site');
  const listView = useListView();
  const save = useSaveListView();
  const summary = useSummary();
  if (listView.isPending) return <p role="status">{t('diary.loading')}</p>;
  if (listView.isError) return <p role="alert">{t('diary.error')}</p>;
  const view = listView.data;
  const limit = summary.data?.limit;
  return (
    <>
      {limit != null && summary.data && <p className={styles.quota}>{t('diary.quota', { used: summary.data.used, limit })}</p>}
      <div className={styles.filters}>
        <Filters view={view} onChange={(next) => save.mutate(next)} />
      </div>
      <StatusTabs view={view} onStatus={(status) => save.mutate({ ...view, status })}>
        <DiaryList view={view} />
      </StatusTabs>
    </>
  );
}
