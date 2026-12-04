import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { ALL, type ListView, STATUSES, type Status } from './model';
import { useSummary } from './hooks';
import styles from './StatusTabs.module.css';

interface Props {
  view: ListView;
  onStatus: (status: Status | null) => void;
  /** Элементы справа от вкладок в той же строке (вид списка). */
  tools?: ReactNode;
  children: ReactNode;
}

/** Вкладки статусов с крупными счётчиками из `GET /me/diary/summary`; содержимое — один список под активной вкладкой. */
export function StatusTabs({ view, onStatus, tools, children }: Props) {
  const { t } = useTranslation('site');
  const { number } = useFormat();
  const summary = useSummary();
  const current = view.status ?? ALL;
  const count = (tab: string) => {
    if (!summary.data) return null;
    return number(tab === ALL ? summary.data.grouped_total : summary.data.grouped[tab as Status]);
  };
  return (
    <Tabs value={current} onValueChange={(next) => onStatus(next === ALL ? null : (next as Status))}>
      <div className={styles.bar}>
        <TabsList bare aria-label={t('diary.tabs')}>
          {[ALL, ...STATUSES].map((tab) => (
            <TabsTrigger key={tab} value={tab} count={count(tab)}>
              {t(`diary.status.${tab}`)}
            </TabsTrigger>
          ))}
        </TabsList>
        {tools}
      </div>
      <TabsContent value={current}>{children}</TabsContent>
    </Tabs>
  );
}
