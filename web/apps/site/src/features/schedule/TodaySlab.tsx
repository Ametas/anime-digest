import { useTranslation } from '@anime-hub/i18n';
import { Button, Panel } from '@anime-hub/ui';
import { Link } from 'react-router';
import { useSchedule, useToday } from './hooks';
import { isOut } from './model';
import { Slot } from './Slot';
import styles from './TodaySlab.module.css';

/** Блок «Сегодня выходит» для главной: серии сегодняшнего дня из расписания и ссылка на всю неделю. */
export function TodaySlab() {
  const { t } = useTranslation('site');
  const now = useToday();
  if (!now) return null;
  return <Today today={now.today} timeZone={now.timeZone} title={t('schedule.todayTitle')} />;
}

function Today({ today, timeZone, title }: { today: string; timeZone: string; title: string }) {
  const { t } = useTranslation('site');
  const schedule = useSchedule(today, today);
  const items = schedule.data?.days.find((d) => d.date === today)?.items ?? [];
  return (
    <Panel
      title={title}
      aria-label={title}
      aside={<Button asChild variant="ghost" size="sm"><Link to="/schedule">{t('schedule.weekLink')}</Link></Button>}
    >
      {schedule.isPending ? <p role="status">{t('schedule.loading')}</p>
        : schedule.isError ? <p role="alert">{t('schedule.error')}</p>
        : items.length === 0 ? <p className={styles.empty}>{t('schedule.emptyToday')}</p>
        : (
          <ul className={styles.list}>
            {items.map((item) => <Slot key={`${item.kind}:${item.title.id}:${item.episode}`} item={item} timeZone={timeZone} out={isOut(item, today, today)} />)}
          </ul>
        )}
      {schedule.data?.approximate && <p role="note" className={styles.note}>{t('schedule.approximate')}</p>}
    </Panel>
  );
}
