import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, DataTable, Panel, Sheet, SkeletonRows } from '@anime-hub/ui';
import { useNavigate } from 'react-router';
import { Facts } from '../../shared/Facts';
import { useVisit } from './hooks';
import { useLabels } from './labels';
import styles from './VisitsScreen.module.css';
import { VisitTable } from './VisitTable';

/** Подробности визита: кто, откуда, что делал по шагам и когда ещё заходил. */
export function VisitSheet({ id, onOpen }: { id: number | null; onOpen: (id: number | null) => void }) {
  const { t } = useTranslation('admin');
  const visit = useVisit(id);
  return (
    <Sheet open={id !== null} onOpenChange={(open) => { if (!open) onOpen(null); }} title={t('visits.sheet.title')} closeLabel={t('visits.sheet.close')}>
      {visit.isPending && <SkeletonRows rows={6} aria-label={t('common.loading')} />}
      {visit.isError && <p role="alert">{t('visits.error')}</p>}
      {visit.data && <Details data={visit.data} onOpen={onOpen} />}
    </Sheet>
  );
}

function Details({ data: { visit: v, hits, others, total }, onOpen }: { data: NonNullable<ReturnType<typeof useVisit>['data']>; onOpen: (id: number) => void }) {
  const { t } = useTranslation('admin');
  const { dateTime, number, span, time } = useFormat();
  const { action, country, device, other, page, person, source } = useLabels();
  const navigate = useNavigate();
  return (
    <div className={styles.screen}>
      <Panel title={person(v)} aside={v.telegram_id !== null && v.telegram_id !== undefined && <Button size="sm" onClick={() => void navigate(`/users?u=${v.telegram_id}`)}>{t('visits.sheet.profile')}</Button>}>
        <Facts
          items={[
            { label: t('visits.columns.when'), value: dateTime(v.started_at) },
            { label: t('visits.columns.from'), value: [source(v.source), v.tag, v.referrer].filter(Boolean).join(' · ') },
            { label: t('visits.sheet.country'), value: country(v.country ?? '?') },
            { label: t('visits.columns.device'), value: [device(v.device), other(v.browser), other(v.os)].join(', ') },
            { label: t('visits.columns.time'), value: span(v.seconds) },
            { label: t('visits.sheet.total'), value: number(total) },
          ]}
        />
      </Panel>
      <Panel title={t('visits.sheet.steps')}>
        <DataTable
          aria-label={t('visits.sheet.steps')}
          minWidth={260}
          columns={[{ key: 'at', label: t('visits.columns.when') }, { key: 'what', label: t('visits.sheet.what') }, { key: 'time', label: t('visits.columns.time'), numeric: true }]}
          rows={hits.map((h, i) => ({
            key: String(i),
            cells: [time(h.at), h.kind === 'action' ? <b key="a">{action(h.name)}</b> : [page(h.name), h.title].filter(Boolean).join(' · '), h.kind === 'view' ? span(h.seconds) : ''],
          }))}
        />
      </Panel>
      {others.length > 0 && (
        <Panel title={t('visits.sheet.others')}>
          <VisitTable items={others} label={t('visits.sheet.others')} onOpen={onOpen} />
        </Panel>
      )}
    </div>
  );
}
