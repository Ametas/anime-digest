import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, Tabs, TabsContent, TabsList, TabsTrigger } from '@anime-hub/ui';
import { useState } from 'react';
import { useSchedule, useToday } from './hooks';
import { addDays, isOut, type IsoDay, weekDays, weekStart } from './model';
import { Slot } from './Slot';
import styles from './ScheduleScreen.module.css';

/** Экран расписания: неделя вкладками-днями со счётчиками серий и лента выбранного дня. Данные собирает воркер; если им нельзя доверять, экран об этом говорит. */
export function ScheduleScreen() {
  const now = useToday();
  if (!now) return <ScheduleLoading />;
  return <Week today={now.today} timeZone={now.timeZone} />;
}

function ScheduleLoading() {
  const { t } = useTranslation('site');
  return <p role="status">{t('schedule.loading')}</p>;
}

function Week({ today, timeZone }: { today: IsoDay; timeZone: string }) {
  const { t } = useTranslation('site');
  const { weekday, dayMonth, number } = useFormat();
  const [from, setFrom] = useState(weekStart(today));
  const [chosen, setChosen] = useState<IsoDay | null>(null);
  const days = weekDays(from);
  const schedule = useSchedule(from, addDays(from, 6));
  const day = chosen && days.includes(chosen) ? chosen : days.includes(today) ? today : from;
  const move = (weeks: number) => { setFrom(addDays(from, weeks * 7)); setChosen(null); };
  const items = (d: IsoDay) => schedule.data?.days.find((x) => x.date === d)?.items ?? [];

  return (
    <div className={styles.screen}>
      <div className={styles.nav}>
        <Button size="sm" aria-label={t('schedule.prevWeek')} onClick={() => move(-1)}>←</Button>
        <span className={styles.range}>{dayMonth(days[0]!)} — {dayMonth(days[6]!)}</span>
        <Button size="sm" aria-label={t('schedule.nextWeek')} onClick={() => move(1)}>→</Button>
        <Button size="sm" variant="ghost" disabled={from === weekStart(today) && day === today} onClick={() => { setFrom(weekStart(today)); setChosen(today); }}>{t('schedule.today')}</Button>
      </div>
      {schedule.data?.approximate && <p role="note" className={styles.note}>{t('schedule.approximate')}</p>}
      {schedule.isError && <p role="alert">{t('schedule.error')}</p>}
      <Tabs value={day} onValueChange={setChosen}>
        <TabsList aria-label={t('schedule.week')}>
          {days.map((d) => (
            <TabsTrigger key={d} value={d} count={schedule.data ? number(items(d).length) : null} aria-current={d === today ? 'date' : undefined}>
              {weekday(d)} {dayMonth(d)}
            </TabsTrigger>
          ))}
        </TabsList>
        <TabsContent value={day}>
          {schedule.isPending ? <p role="status">{t('schedule.loading')}</p> : items(day).length === 0 ? (
            <p className={styles.empty}><b>{t('schedule.empty.title')}</b> {t('schedule.empty.hint')}</p>
          ) : (
            <ul className={styles.list}>
              {items(day).map((item) => <Slot key={`${item.kind}:${item.title.id}:${item.episode}`} item={item} timeZone={timeZone} out={isOut(item, day, today)} />)}
            </ul>
          )}
        </TabsContent>
      </Tabs>
    </div>
  );
}
