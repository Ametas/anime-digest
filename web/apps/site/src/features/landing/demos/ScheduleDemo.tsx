import { useTranslation } from '@anime-hub/i18n';
import { DayTabs } from '@anime-hub/ui';
import { type CSSProperties, useState } from 'react';
import styles from '../Demos.module.css';
import { SampleCover } from './SampleCover';

interface Item { name: string; ep: string; time: string; forecast?: boolean }

/** Неделя выходов на текущей неделе: числа настоящие, серии — пример. */
export function ScheduleDemo() {
  const { t } = useTranslation('site');
  const names = t('landing.features.schedule.days', { returnObjects: true }) as string[];
  const items = t('landing.features.schedule.items', { returnObjects: true }) as Record<string, Item[]>;
  const [day, setDay] = useState('2');
  const now = new Date();
  const monday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - ((now.getDay() + 6) % 7));
  const days = names.map((weekday, i) => {
    const date = new Date(monday.getFullYear(), monday.getMonth(), monday.getDate() + i);
    const n = items[String(i)]?.length ?? 0;
    return { value: String(i), weekday, number: String(date.getDate()), note: n ? t('landing.features.schedule.count', { count: n }) : '', today: date.toDateString() === now.toDateString() };
  });
  const list = items[day] ?? [];
  return (
    <DayTabs days={days} value={day} onValueChange={setDay} aria-label={t('landing.features.schedule.week')}>
      {list.length === 0 ? (
        <p className={styles.muted}>{t('landing.features.schedule.empty')}</p>
      ) : (
        <ul className={styles.rows}>
          {list.map((e, i) => (
            <li key={`${day}-${e.name}`} className={styles.row} style={{ '--i': i } as CSSProperties}>
              <SampleCover name={e.name} />
              <div className={styles.rowText}>
                <b>{e.name}</b>
                <small>{e.forecast ? `${e.ep} · ${t('landing.features.schedule.forecast')}` : e.ep}</small>
              </div>
              <span className={styles.time}>{e.time}</span>
            </li>
          ))}
        </ul>
      )}
    </DayTabs>
  );
}
