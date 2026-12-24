import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, DataTable } from '@anime-hub/ui';
import { Cluster } from '../../shared/Cluster';
import type { VisitRow } from './hooks';
import { useLabels } from './labels';

/** Таблица визитов: одна у журнала и у истории посетителя. Строка открывает подробности. */
export function VisitTable({ items, label, onOpen }: { items: readonly VisitRow[]; label: string; onOpen: (id: number) => void }) {
  const { t } = useTranslation('admin');
  const { dateTime, number, span } = useFormat();
  const { country, device, other, page, person, source } = useLabels();
  return (
    <DataTable
      aria-label={label}
      minWidth={860}
      columns={[
        ...(['when', 'who', 'from', 'path', 'device'] as const).map((key) => ({ key, label: t(`visits.columns.${key}`) })),
        ...(['views', 'actions', 'time'] as const).map((key) => ({ key, label: t(`visits.columns.${key}`), numeric: true })),
      ]}
      rows={items.map((v) => ({
        key: String(v.id),
        open: true,
        cells: [
          <Button key="open" variant="row" onClick={() => onOpen(v.id)}>{dateTime(v.started_at)}</Button>,
          <Cluster key="who">{person(v)}{!v.repeated && <Badge>{t('visits.new')}</Badge>}</Cluster>,
          [source(v.source), v.tag || v.referrer].filter(Boolean).join(' · '),
          v.entry_page === v.exit_page ? page(v.entry_page) : `${page(v.entry_page)} → ${page(v.exit_page)}`,
          [v.country && country(v.country), device(v.device), other(v.browser), other(v.os)].filter(Boolean).join(', '),
          number(v.views),
          number(v.actions),
          span(v.seconds),
        ],
      }))}
    />
  );
}
