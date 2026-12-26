import { useFormat, useTranslation } from '@anime-hub/i18n';
import { isoDay, onDay, toClock } from './plan';
import styles from './Schedule.module.css';
import type { Channel } from '../useEditorial';
import { useSchedule } from './useSchedule';

/** Одной строкой: что и когда выходит сегодня в этом канале. Пока расписание не пришло или не загрузилось, строки нет: оно есть в шторке. */
export function TodayLine({ channel }: { channel: Channel }) {
  const { t } = useTranslation('admin');
  const { dayMonth } = useFormat();
  const { data } = useSchedule(channel);
  if (!data) return null;
  const { plan, today, outlook } = data;
  if (plan.paused_until && plan.paused_until >= today) return <p className={styles.warn} role="status">{t('editorial.plan.paused', { day: dayMonth(plan.paused_until) })}</p>;
  const slots = [
    ...(plan.digest && plan.digest.mode !== 'manual' ? [{ minute: plan.digest.publish_minute, name: t('editorial.posts.digest') }] : []),
    ...onDay(plan, isoDay(today)).filter((r) => r.mode !== 'manual').map((r) => {
      const state = outlook.find((o) => o.rubric === r.rubric)?.today;
      const name = t(`editorial.rubrics.${r.rubric}`);
      return { minute: r.publish_minute, name: state ? `${name} (${t(`editorial.state.${state}`)})` : name };
    }),
  ].sort((a, b) => a.minute - b.minute);
  const list = slots.map((s) => `${toClock(s.minute)} ${s.name}`).join(' · ');
  return <p className={styles.hint}>{list ? t('editorial.plan.today', { list }) : t('editorial.plan.nothingToday')}</p>;
}
