import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Accordion, AccordionItem, DataTable, Panel, StackedDays } from '@anime-hub/ui';
import type { Report } from './hooks';

/** Посетители по дням: вошедшие и гости. Те же числа есть таблицей под графиком. */
export function Trend({ report }: { report: Report }) {
  const { t } = useTranslation('admin');
  const { dayMonth, dayNumeric, number } = useFormat();
  return (
    <Panel title={t('visits.trend.title')} aside={t('visits.trend.note')} flow>
      <StackedDays
        aria-label={t('visits.trend.title')}
        series={[t('visits.trend.users'), t('visits.trend.guests')]}
        format={number}
        days={report.days.map((d) => ({ key: d.day, label: dayNumeric(d.day), title: dayMonth(d.day), values: [d.users, d.guests] }))}
      />
      <Accordion type="single" collapsible>
        <AccordionItem value="table" title={t('visits.trend.table')}>
          <DataTable
            aria-label={t('visits.trend.title')}
            columns={[
              { key: 'day', label: t('visits.trend.day') },
              ...(['users', 'guests', 'visits', 'views'] as const).map((key) => ({ key, label: t(`visits.trend.${key}`), numeric: true })),
            ]}
            rows={[...report.days].reverse().map((d) => ({ key: d.day, dim: d.visits === 0, cells: [dayMonth(d.day), number(d.users), number(d.guests), number(d.visits), number(d.views)] }))}
          />
        </AccordionItem>
      </Accordion>
    </Panel>
  );
}
