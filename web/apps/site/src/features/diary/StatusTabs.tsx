import { useTranslation } from '@anime-hub/i18n';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { ALL, type ListView, STATUSES, type Status } from './model';
import { useSummary } from './hooks';

interface Props {
  view: ListView;
  onStatus: (status: Status | null) => void;
  children: ReactNode;
}

/** Вкладки статусов со счётчиками из `GET /me/diary/summary`; содержимое — один список под активной вкладкой. */
export function StatusTabs({ view, onStatus, children }: Props) {
  const { t } = useTranslation('site');
  const summary = useSummary();
  const current = view.status ?? ALL;
  const count = (tab: string) => {
    if (!summary.data) return null;
    return tab === ALL ? summary.data.grouped_total : summary.data.grouped[tab as Status];
  };
  return (
    <Tabs value={current} onValueChange={(next) => onStatus(next === ALL ? null : (next as Status))}>
      <TabsList aria-label={t('diary.tabs')}>
        {[ALL, ...STATUSES].map((tab) => (
          <TabsTrigger key={tab} value={tab}>
            {t(`diary.status.${tab}`)} {count(tab) !== null && <span aria-label={t('diary.count', { count: count(tab) ?? 0 })}>{count(tab)}</span>}
          </TabsTrigger>
        ))}
      </TabsList>
      <TabsContent value={current}>{children}</TabsContent>
    </Tabs>
  );
}
