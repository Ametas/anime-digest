import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, DataTable, Panel, Skeleton, toast } from '@anime-hub/ui';
import { useIgnoreQuarantine, useQuarantine } from './hooks';

/** Карантин каталога: открытые случаи с кнопкой «Игнорировать». Слияние и привязку решает отдельная ручка закреплений (позже). */
export function QuarantinePanel() {
  const { t } = useTranslation('admin');
  const { dateTime } = useFormat();
  const q = useQuarantine();
  const ignore = useIgnoreQuarantine();
  return (
    <Panel title={t('catalog.quarantine.title')} aside={q.data ? t('catalog.quarantine.open', { count: q.data.open_total }) : undefined}>
      {q.isPending && <Skeleton width="100%" height="4rem" />}
      {q.isError && <p role="alert">{t('catalog.error')}</p>}
      {q.data && q.data.items.length === 0 && <p>{t('catalog.quarantine.empty')}</p>}
      {q.data && q.data.items.length > 0 && (
        <DataTable
          aria-label={t('catalog.quarantine.title')}
          minWidth={640}
          columns={[
            { key: 'src', label: t('catalog.quarantine.source') },
            { key: 'kind', label: t('catalog.quarantine.kind') },
            { key: 'detail', label: t('catalog.quarantine.detail') },
            { key: 'when', label: t('catalog.quarantine.when'), numeric: true },
            { key: 'act', label: '' },
          ]}
          rows={q.data.items.map((i) => ({
            key: String(i.id),
            cells: [
              `${i.provider} · ${i.external_id}`,
              i.kind,
              i.detail ?? '—',
              dateTime(i.created_at),
              <Button key="a" variant="outline" size="sm" loading={ignore.isPending && ignore.variables === i.id} onClick={() => ignore.mutate(i.id, { onSuccess: () => toast(t('catalog.quarantine.ignored')), onError: () => toast(t('catalog.quarantine.failed')) })}>{t('catalog.quarantine.ignore')}</Button>,
            ],
          }))}
        />
      )}
    </Panel>
  );
}
