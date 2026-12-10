import { SkeletonRows } from '@anime-hub/ui';
import { useTranslation } from '@anime-hub/i18n';
import { TodaySlab } from '../schedule';
import { ContinuationsBlock } from './ContinuationsBlock';
import { ContinueSlab } from './ContinueSlab';
import { DiaryList } from './DiaryList';
import { Filters } from './Filters';
import { useDiarySettings, useListView, useSaveDiarySettings, useSaveListView } from './hooks';
import { QuotaStrip } from './QuotaStrip';
import { StatusTabs } from './StatusTabs';
import { useStoredMode } from './useStoredMode';
import { ViewTools } from './ViewTools';
import styles from './DiaryScreen.module.css';

/** Экран дневника: «Продолжить», вкладки, фильтры, список. Лимит тарифа берётся из API; клиент сам ничего не ограничивает. */
export function DiaryScreen() {
  const { t } = useTranslation('site');
  const listView = useListView();
  const save = useSaveListView();
  const settings = useDiarySettings();
  const saveSettings = useSaveDiarySettings();
  const [mode, setMode] = useStoredMode();
  if (listView.isPending) return <SkeletonRows rows={5} aria-label={t('diary.loading')} />;
  if (listView.isError) return <p role="alert">{t('diary.error')}</p>;
  const view = listView.data;
  const grouped = settings.data?.group_franchises ?? true;
  return (
    <>
      <QuotaStrip />
      <div className={styles.hero}>
        <ContinueSlab />
        <TodaySlab />
      </div>
      <ContinuationsBlock />
      <StatusTabs
        view={view}
        onStatus={(status) => save.mutate({ ...view, status })}
        tools={<ViewTools mode={mode} onMode={setMode} grouped={grouped} onGrouped={(g) => saveSettings.mutate({ group_franchises: g })} />}
      >
        <div className={styles.filters}>
          <Filters view={view} onChange={(next) => save.mutate(next)} />
        </div>
        <DiaryList view={view} mode={mode} grouped={grouped} />
      </StatusTabs>
    </>
  );
}
