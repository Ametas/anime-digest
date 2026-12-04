import { useTranslation } from '@anime-hub/i18n';
import { ContinueSlab } from './ContinueSlab';
import { DiaryList } from './DiaryList';
import { Filters } from './Filters';
import { useDiarySettings, useListView, useSaveDiarySettings, useSaveListView, useSummary } from './hooks';
import { StatusTabs } from './StatusTabs';
import { useStoredMode } from './useStoredMode';
import { ViewTools } from './ViewTools';
import styles from './DiaryScreen.module.css';

/** Экран дневника: «Продолжить», вкладки, фильтры, список. Лимит тарифа берётся из API; клиент сам ничего не ограничивает. */
export function DiaryScreen() {
  const { t } = useTranslation('site');
  const listView = useListView();
  const save = useSaveListView();
  const summary = useSummary();
  const settings = useDiarySettings();
  const saveSettings = useSaveDiarySettings();
  const [mode, setMode] = useStoredMode();
  if (listView.isPending) return <p role="status">{t('diary.loading')}</p>;
  if (listView.isError) return <p role="alert">{t('diary.error')}</p>;
  const view = listView.data;
  const limit = summary.data?.limit;
  const grouped = settings.data?.group_franchises ?? true;
  return (
    <>
      <ContinueSlab />
      {limit != null && summary.data && <p className={styles.quota}>{t('diary.quota', { used: summary.data.used, limit })}</p>}
      <StatusTabs view={view} onStatus={(status) => save.mutate({ ...view, status })}>
        <div className={styles.filters}>
          <Filters view={view} onChange={(next) => save.mutate(next)} />
          <ViewTools mode={mode} onMode={setMode} grouped={grouped} onGrouped={(g) => saveSettings.mutate({ group_franchises: g })} />
        </div>
        <DiaryList view={view} mode={mode} grouped={grouped} />
      </StatusTabs>
    </>
  );
}
