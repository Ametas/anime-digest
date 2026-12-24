import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Bars, Heatmap, Panel } from '@anime-hub/ui';
import { usePercent } from '../../shared/format';
import type { Report } from './hooks';

const HOURS = Array.from({ length: 24 }, (_, h) => h);
const DAYS = [1, 2, 3, 4, 5, 6, 7];
/** Любой понедельник: по нему берём названия дней недели. */
const MONDAY = 5;

/** Когда заходят: часы по горизонтали, дни недели по вертикали. */
export function HoursPanel({ report }: { report: Report }) {
  const { t } = useTranslation('admin');
  const { weekday, number } = useFormat();
  const found = new Map(report.hours.map((h) => [`${h.weekday}-${h.hour}`, h.visits]));
  const names = DAYS.map((d) => weekday(`2026-01-${String(MONDAY + d - 1).padStart(2, '0')}`));
  const busiest = [...report.hours].sort((a, b) => b.visits - a.visits)[0];
  return (
    <Panel title={t('visits.hours.title')} aside={t('visits.hours.note')} flow>
      <Heatmap
        aria-label={busiest ? t('visits.hours.busiest', { day: names[busiest.weekday - 1], hour: busiest.hour, visits: number(busiest.visits) }) : t('visits.empty')}
        rowLabels={names}
        monthLabels={HOURS.filter((h) => h % 3 === 0).map((h) => ({ column: h, label: String(h) }))}
        legend={{ less: t('visits.hours.less'), more: t('visits.hours.more') }}
        cells={HOURS.flatMap((h) => DAYS.map((d) => {
          const visits = found.get(`${d}-${h}`) ?? 0;
          return { key: `${d}-${h}`, value: visits, title: t('visits.hours.cell', { day: names[d - 1], hour: h, visits: number(visits) }) };
        }))}
      />
      {busiest && <p>{t('visits.hours.busiest', { day: names[busiest.weekday - 1], hour: busiest.hour, visits: number(busiest.visits) })}</p>}
    </Panel>
  );
}

/** Путь от гостя до постоянного пользователя. */
export function FunnelPanel({ report }: { report: Report }) {
  const { t } = useTranslation('admin');
  const { number } = useFormat();
  const percent = usePercent();
  const { guests, entered, added, returned } = report.funnel;
  // первые два шага — числа одного периода, дальше доля от вошедших; вошедших бывает больше, чем гостей (вход без захода гостем), тогда доли нет
  const steps = [
    { key: 'guests', value: guests, share: null },
    { key: 'entered', value: entered, share: guests >= entered && guests > 0 ? entered / guests : null },
    { key: 'added', value: added, share: entered > 0 ? added / entered : null },
    { key: 'returned', value: returned, share: entered > 0 ? returned / entered : null },
  ];
  return (
    <Panel title={t('visits.funnel.title')} flow>
      <Bars aria-label={t('visits.funnel.title')} items={steps.map((s) => ({ key: s.key, label: t(`visits.funnel.${s.key}`), value: s.value, valueLabel: s.share === null ? number(s.value) : `${number(s.value)} · ${percent(s.share)}` }))} />
      <p>{t('visits.funnel.hint')}</p>
    </Panel>
  );
}
