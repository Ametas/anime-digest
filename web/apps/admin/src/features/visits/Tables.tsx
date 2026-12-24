import { useFormat, useTranslation } from '@anime-hub/i18n';
import { DataTable, Panel } from '@anime-hub/ui';
import { usePercent } from '../../shared/format';
import type { Report } from './hooks';
import { useLabels } from './labels';

/** Куда заходят: просмотры, время и с каких страниц начинают и уходят. */
export function PagesPanel({ report }: { report: Report }) {
  const { t } = useTranslation('admin');
  const { number, span } = useFormat();
  const { page } = useLabels();
  return (
    <Panel title={t('visits.pagesTitle')}>
      {report.pages.length === 0 ? <p>{t('visits.empty')}</p> : (
        <DataTable
          aria-label={t('visits.pagesTitle')}
          columns={[{ key: 'page', label: t('visits.columns.page') }, ...(['views', 'people', 'time', 'entries', 'exits'] as const).map((key) => ({ key, label: t(`visits.columns.${key}`), numeric: true }))]}
          rows={report.pages.map((p) => ({ key: p.page, cells: [page(p.page), number(p.views), number(p.people), span(p.seconds), number(p.entries), number(p.exits)] }))}
        />
      )}
    </Panel>
  );
}

/** Какие страницы тайтлов открывают. */
export function TitlesPanel({ report }: { report: Report }) {
  const { t } = useTranslation('admin');
  const { number } = useFormat();
  return (
    <Panel title={t('visits.titlesTitle')}>
      {report.titles.length === 0 ? <p>{t('visits.empty')}</p> : (
        <DataTable
          aria-label={t('visits.titlesTitle')}
          minWidth={260}
          columns={[{ key: 'name', label: t('visits.columns.title') }, { key: 'views', label: t('visits.columns.views'), numeric: true }, { key: 'people', label: t('visits.columns.people'), numeric: true }]}
          rows={report.titles.map((x) => ({ key: String(x.id), cells: [x.name, number(x.views), number(x.people)] }))}
        />
      )}
    </Panel>
  );
}

/** С каких сайтов и меток приходят. */
export function OriginsPanel({ report }: { report: Report }) {
  const { t } = useTranslation('admin');
  const { number } = useFormat();
  const rows = [...report.tags.map((x) => ({ ...x, kind: 'tag' })), ...report.referrers.map((x) => ({ ...x, kind: 'site' }))];
  return (
    <Panel title={t('visits.originsTitle')}>
      {rows.length === 0 ? <p>{t('visits.empty')}</p> : (
        <DataTable
          aria-label={t('visits.originsTitle')}
          minWidth={260}
          columns={[{ key: 'key', label: t('visits.originName') }, { key: 'kind', label: t('visits.columns.kind') }, { key: 'visits', label: t('visits.columns.visits'), numeric: true }]}
          rows={rows.map((x) => ({ key: `${x.kind}-${x.key}`, cells: [x.key, t(`visits.originKind.${x.kind}`), number(x.count)] }))}
        />
      )}
    </Panel>
  );
}

/** Возвращаемость: какая часть пришедших впервые на неделе была на сайте в следующие. */
export function CohortsPanel({ report }: { report: Report }) {
  const { t } = useTranslation('admin');
  const { dayMonth, number } = useFormat();
  const percent = usePercent();
  const weeks = Math.max(0, ...report.cohorts.map((c) => c.returned.length));
  return (
    <Panel title={t('visits.cohorts.title')} aside={t('visits.cohorts.note')}>
      {report.cohorts.length === 0 ? <p>{t('visits.empty')}</p> : (
        <DataTable
          aria-label={t('visits.cohorts.title')}
          columns={[
            { key: 'week', label: t('visits.cohorts.week') },
            { key: 'people', label: t('visits.columns.people'), numeric: true },
            ...Array.from({ length: weeks }, (_, i) => ({ key: String(i + 1), label: t('visits.cohorts.after', { n: i + 1 }), numeric: true })),
          ]}
          rows={[...report.cohorts].reverse().map((c) => ({
            key: c.week,
            cells: [dayMonth(c.week), number(c.people), ...Array.from({ length: weeks }, (_, i) => (c.returned[i] === undefined ? '' : percent(c.returned[i] / c.people)))],
          }))}
        />
      )}
    </Panel>
  );
}
