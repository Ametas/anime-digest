import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Stat } from '@anime-hub/ui';
import { usePercent } from '../../shared/format';
import type { Report } from './hooks';
import styles from './VisitsScreen.module.css';

const per = (sum: number, count: number) => (count > 0 ? sum / count : 0);

/** Главные числа периода; под каждым, насколько оно изменилось против такого же отрезка раньше. */
export function Totals({ report }: { report: Report }) {
  const { t, i18n } = useTranslation('admin');
  const { number, span } = useFormat();
  const percent = usePercent();
  const signed = new Intl.NumberFormat(i18n.language, { style: 'percent', maximumFractionDigits: 0, signDisplay: 'exceptZero' });
  const { totals: now, previous: was } = report;
  const change = (a: number, b: number) => (b > 0 ? t('visits.change', { value: signed.format(a / b - 1) }) : t('visits.noChange'));
  const tiles = [
    { key: 'people', value: number(now.people), hint: change(now.people, was.people) },
    { key: 'visits', value: number(now.visits), hint: change(now.visits, was.visits) },
    { key: 'views', value: number(now.views), hint: change(now.views, was.views) },
    { key: 'actions', value: number(now.actions), hint: change(now.actions, was.actions) },
    { key: 'time', value: span(per(now.seconds, now.visits)), hint: change(per(now.seconds, now.visits), per(was.seconds, was.visits)) },
    { key: 'bounces', value: percent(per(now.bounces, now.visits)), hint: t('visits.totals.bouncesHint') },
    { key: 'newcomers', value: percent(per(now.newcomers, now.people)), hint: t('visits.totals.newcomersHint') },
    { key: 'online', value: number(report.online), hint: t('visits.totals.onlineHint') },
  ];
  return (
    <div data-appear className={styles.totals}>
      {tiles.map((s) => <Stat key={s.key} compact label={t(`visits.totals.${s.key}`)} value={s.value} hint={s.hint} />)}
    </div>
  );
}
