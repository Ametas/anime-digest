import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Progress } from '@anime-hub/ui';
import { type ChannelSchedule, loadTone, type SchedulePlan, weekLoad } from './plan';
import styles from './Schedule.module.css';

/** Загрузка недели по черновику: сколько постов выйдет против нормы, сколько это в день и сколько уже вышло. По дням она разложена на вкладках. */
export function WeekLoad({ plan, schedule }: { plan: SchedulePlan; schedule: ChannelSchedule }) {
  const { t } = useTranslation('admin');
  const { number } = useFormat();
  const days = weekLoad(plan);
  const total = days.reduce((a, b) => a + b, 0);
  const heavy = days.filter((n) => n > schedule.day_load).length;
  const tone = loadTone(total, schedule.week_load);
  const done = schedule.published.reduce((a, b) => a + b, 0);
  const verdict = tone === 'normal' ? (heavy > 0 ? 'heavyDays' : total === 0 ? 'none' : 'fine') : tone;
  return (
    <section className={styles.load} aria-label={t('editorial.plan.load')}>
      <p className={styles.loadHead}>
        <strong>{t('editorial.plan.loadOf', { n: total, norm: schedule.week_load })}</strong>
        <span>{t('editorial.plan.perDay', { n: number(Math.round((total / 7) * 10) / 10) })}</span>
        <span>{t('editorial.plan.done', { n: done })}</span>
      </p>
      <Progress value={(total / schedule.week_load) * 100} tone={heavy > 0 && tone === 'normal' ? 'warn' : tone} aria-label={t('editorial.plan.load')} />
      <p className={verdict === 'fine' ? styles.hint : styles.warn} role="status">{t(`editorial.plan.verdict.${verdict}`, { count: heavy, day: schedule.day_load })}</p>
    </section>
  );
}
