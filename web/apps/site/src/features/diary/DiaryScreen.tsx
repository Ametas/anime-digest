import { Skeleton, SkeletonGroup } from '@anime-hub/ui';
import { useTranslation } from '@anime-hub/i18n';
import { useState } from 'react';
import { useStored } from '../../useStored';
import { MediaSwitch, useMedia } from '../media';
import { TodaySlab } from '../schedule';
import { CommandEntry } from './commands/CommandEntry';
import { ContinuationsBlock } from './ContinuationsBlock';
import { ContinueSlab } from './ContinueSlab';
import { DiaryList, ListSkeleton } from './DiaryList';
import { Filters } from './Filters';
import { useDiarySettings, useListView, useSaveDiarySettings, useSaveListView } from './hooks';
import { QuotaStrip } from './QuotaStrip';
import { type ListView, MODE_KEY, MODES, type ViewMode } from './model';
import { StatusTabs } from './StatusTabs';
import { ViewTools } from './ViewTools';
import styles from './DiaryScreen.module.css';
import tabs from './StatusTabs.module.css';

/** Заглушка экрана дневника в его раскладке: «Продолжить» и «Сегодня выходит», ряд вкладок, обложки списка. */
function DiarySkeleton({ mode }: { mode: ViewMode }) {
  const { t } = useTranslation('site');
  return (
    <SkeletonGroup aria-label={t('diary.loading')}>
      <div className={styles.hero}>
        <Skeleton width="100%" height="15rem" />
        <Skeleton width="100%" height="15rem" />
      </div>
      <div className={tabs.bar}>
        <Skeleton width="min(32rem, 70%)" height="2.5rem" />
      </div>
      <ListSkeleton mode={mode} />
    </SkeletonGroup>
  );
}

const MANGA_VIEW: ListView = { status: null, sort: 'recent', genre_id: null, rating: null, tracked: false };

/** Раздел манги: те же вкладки и список, но без расписания, продолжений, франшиз и уведомлений — их у манги нет. Вид списка живёт, пока открыт экран. */
function MangaDiary() {
  const [view, setView] = useState(MANGA_VIEW);
  const [mode, setMode] = useStored(MODE_KEY, MODES);
  return (
    <>
      <QuotaStrip media="manga" />
      <div className={styles.solo}><ContinueSlab media="manga" /></div>
      <ContinuationsBlock media="manga" />
      <StatusTabs media="manga" view={view} onStatus={(status) => setView({ ...view, status })} tools={<ViewTools mode={mode} onMode={setMode} />}>
        <div className={styles.filters}>
          <Filters media="manga" view={view} onChange={setView} />
        </div>
        <DiaryList media="manga" view={view} mode={mode} grouped={false} />
      </StatusTabs>
    </>
  );
}

/** Экран дневника с переключателем «Аниме / Манга». */
export function DiaryScreen() {
  const { media } = useMedia();
  return (
    <>
      <div className={styles.top}>
        <MediaSwitch />
        {media !== 'manga' && <CommandEntry />}
      </div>
      {media === 'manga' ? <MangaDiary /> : <AnimeDiary />}
    </>
  );
}

/** Раздел аниме: «Продолжить», вкладки, фильтры, список. Лимит тарифа берётся из API; клиент сам ничего не ограничивает. */
function AnimeDiary() {
  const { t } = useTranslation('site');
  const listView = useListView();
  const save = useSaveListView();
  const settings = useDiarySettings();
  const saveSettings = useSaveDiarySettings();
  const [mode, setMode] = useStored(MODE_KEY, MODES);
  if (listView.isPending) return <DiarySkeleton mode={mode} />;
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
