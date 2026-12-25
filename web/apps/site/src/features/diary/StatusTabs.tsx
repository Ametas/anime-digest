import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Tabs, TabsList, TabsPages, TabsTrigger } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { useGestureHint } from '../gestures';
import { type Media, wordsFor } from '../media';
import { ALL, type ListView, STATUSES, type Status } from './model';
import { useSummary } from './hooks';
import styles from './StatusTabs.module.css';

interface Props {
  media?: Media;
  view: ListView;
  onStatus: (status: Status | null) => void;
  /** Элементы справа от вкладок в той же строке (вид списка). */
  tools?: ReactNode;
  children: ReactNode;
}

const TABS = [ALL, ...STATUSES];

/** Вкладки статусов с крупными счётчиками из `GET /me/diary/summary`; содержимое — один список под активной вкладкой, листается свайпом. */
export function StatusTabs({ media = 'anime', view, onStatus, tools, children }: Props) {
  const { t } = useTranslation('site');
  const { number } = useFormat();
  const summary = useSummary(media);
  const current = view.status ?? ALL;
  const hint = useGestureHint('tabs', true);
  const choose = (next: string) => onStatus(next === ALL ? null : (next as Status));
  const count = (tab: string) => {
    if (!summary.data) return null;
    return number(tab === ALL ? summary.data.grouped_total : summary.data.grouped[tab as Status]);
  };
  return (
    <Tabs value={current} onValueChange={choose}>
      <div className={styles.bar}>
        <TabsList bare aria-label={t('diary.tabs')}>
          {TABS.map((tab) => (
            <TabsTrigger key={tab} value={tab} count={count(tab)}>
              {t(`diary.status.${tab}`, { context: wordsFor(media) })}
            </TabsTrigger>
          ))}
        </TabsList>
        {tools}
      </div>
      <TabsPages values={TABS} value={current} onValueChange={choose} onSwipe={hint.learned} hint={hint.shown ? t('diary.swipe') : undefined}>{children}</TabsPages>
    </Tabs>
  );
}
