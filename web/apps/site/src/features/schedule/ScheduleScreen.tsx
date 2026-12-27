import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, DayTabs, DayTabsSkeleton, EmptyState, Segmented, SkeletonGroup, SkeletonList } from '@anime-hub/ui';
import { useState } from 'react';
import { useStored } from '../../useStored';
import { useGestureHint } from '../gestures';
import { useSchedule, useToday } from './hooks';
import { addDays, type IsoDay, isOut, type ScheduleItem, SCOPES, weekDays, weekStart } from './model';
import { Slot } from './Slot';
import styles from './ScheduleScreen.module.css';

/** Экран расписания: свои тайтлы или весь каталог, неделя карточками-днями со счётчиками серий и лента выбранного дня с линией «сейчас». Если расписанию нельзя доверять, экран об этом говорит. */
export function ScheduleScreen() {
  const now = useToday();
  const { t } = useTranslation('site');
  if (!now) {
    return (
      <SkeletonGroup aria-label={t('schedule.loading')}>
        <DayTabsSkeleton />
        <SkeletonList rows={4} thumb="cover" trailing />
      </SkeletonGroup>
    );
  }
  return <Week today={now.today} timeZone={now.timeZone} />;
}

function Week({ today, timeZone }: { today: IsoDay; timeZone: string }) {
  const { t } = useTranslation('site');
  const { weekday, time } = useFormat();
  const [from, setFrom] = useState(weekStart(today));
  const [chosen, setChosen] = useState<IsoDay | null>(null);
  const days = weekDays(from);
  const [scope, setScope] = useStored('schedule-scope', SCOPES);
  const schedule = useSchedule(from, addDays(from, 6), scope);
  const day = chosen && days.includes(chosen) ? chosen : days.includes(today) ? today : from;
  const move = (weeks: number) => { setFrom(addDays(from, weeks * 7)); setChosen(null); };
  // листнули за воскресенье или понедельник: соседняя неделя с ближайшего дня
  const turn = (step: 1 | -1) => {
    const next = addDays(from, step * 7);
    setFrom(next);
    setChosen(step > 0 ? next : addDays(next, 6));
  };
  const hint = useGestureHint('tabs', true);
  const itemsOf = (d: IsoDay): ScheduleItem[] => schedule.data?.days.find((x) => x.date === d)?.items ?? [];
  const items = itemsOf(day);
  const nowStamp = new Date();
  const firstUpcoming = day === today ? items.findIndex((item) => !isOut(item, day, today, nowStamp)) : -1;
  const nowLine = <li key="now" className={styles.now}><span>{t('schedule.now', { time: time(nowStamp, timeZone) })}</span></li>;

  return (
    <div>
      <div className={styles.nav}>
        <Segmented size="sm" className={styles.scope} aria-label={t('schedule.scope.label')} value={scope} onValueChange={setScope} options={SCOPES.map((s) => ({ value: s, label: t(`schedule.scope.${s}`) }))} />
        <Button size="sm" aria-label={t('schedule.prevWeek')} onClick={() => move(-1)}>←</Button>
        <Button size="sm" aria-label={t('schedule.nextWeek')} onClick={() => move(1)}>→</Button>
        <Button size="sm" variant="ghost" disabled={from === weekStart(today) && day === today} onClick={() => { setFrom(weekStart(today)); setChosen(today); }}>{t('schedule.today')}</Button>
      </div>
      {schedule.data?.approximate && <p role="note" className={styles.note}>{t('schedule.approximate')}</p>}
      {schedule.isError && <p role="alert">{t('schedule.error')}</p>}
      <DayTabs
        aria-label={t('schedule.week')}
        value={day}
        onValueChange={setChosen}
        onEdge={turn}
        onSwipe={hint.learned}
        hint={hint.shown ? t('schedule.swipe') : undefined}
        days={days.map((d) => ({
          value: d,
          weekday: weekday(d),
          number: String(Number(d.slice(8))),
          note: schedule.data ? t('schedule.count', { count: itemsOf(d).length }) : '',
          today: d === today,
        }))}
      >
        {schedule.isPending ? <SkeletonList rows={4} thumb="cover" trailing aria-label={t('schedule.loading')} /> : items.length === 0 ? (
          <EmptyState title={t('schedule.empty.title')}>{t(scope === 'catalog' && day > today ? 'schedule.empty.ahead' : 'schedule.empty.hint')}</EmptyState>
        ) : (
          <ul className={styles.list}>
            {items.flatMap((item, i) => [
              ...(i === firstUpcoming ? [nowLine] : []),
              <Slot key={`${item.kind}:${item.title.id}:${item.episode}`} item={item} timeZone={timeZone} out={isOut(item, day, today, nowStamp)} />,
            ])}
            {day === today && firstUpcoming === -1 && nowLine}
          </ul>
        )}
      </DayTabs>
    </div>
  );
}
