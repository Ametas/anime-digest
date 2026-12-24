import { useTranslation } from '@anime-hub/i18n';
import { Button, Panel, SkeletonRows } from '@anime-hub/ui';
import { useState } from 'react';
import { type Filters, useJournal } from './hooks';
import { VisitSheet } from './VisitSheet';
import { VisitTable } from './VisitTable';

/** Журнал визитов: новые сверху. */
export function Journal({ filters, person, onReset }: { filters: Filters; person: number | null; onReset: () => void }) {
  const { t } = useTranslation('admin');
  const [open, setOpen] = useState<number | null>(null);
  const journal = useJournal(filters, person);
  const items = journal.data?.pages.flatMap((p) => p.items) ?? [];
  return (
    <Panel title={person === null ? t('visits.journal.title') : t('visits.journal.of', { id: person })} aside={person !== null && <Button size="sm" onClick={onReset}>{t('visits.journal.all')}</Button>} flow>
      {journal.isPending && <SkeletonRows rows={5} aria-label={t('common.loading')} />}
      {journal.isError && <p role="alert">{t('visits.error')}</p>}
      {journal.isSuccess && items.length === 0 && <p>{t('visits.empty')}</p>}
      {items.length > 0 && <VisitTable items={items} label={t('visits.journal.title')} onOpen={setOpen} />}
      {journal.hasNextPage && <Button loading={journal.isFetchingNextPage} onClick={() => void journal.fetchNextPage()}>{t('visits.journal.more')}</Button>}
      <VisitSheet id={open} onOpen={setOpen} />
    </Panel>
  );
}
