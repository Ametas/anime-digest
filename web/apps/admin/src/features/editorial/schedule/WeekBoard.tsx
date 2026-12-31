import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, Dot, PlusIcon, Progress, Reveal } from '@anime-hub/ui';
import { type ReactNode } from 'react';
import { type Code, DIGEST, rubricLabel } from '../rubrics';
import { dotOf } from '../states';
import type { EditorialPost } from '../useEditorial';
import type { Place } from './PlaceCard';
import { type ChannelSchedule, dayLoad, isoDay, loadTone, onDay, type SchedulePlan, toClock, WEEK, weekDates } from './plan';
import styles from './WeekBoard.module.css';

interface BoardProps {
  schedule: ChannelSchedule;
  plan: SchedulePlan;
  posts: readonly EditorialPost[];
  place: Place | null;
  onPick: (place: Place) => void;
  /** Узкий экран: дни идут друг под другом, а карточка выбранного места раскрывается прямо под ним (`null` — ничего не выбрано). */
  inline?: ReactNode;
}

/** Свежая версия выпуска за день: тесты не в счёт, история приходит от новых к старым. */
const postOf = (posts: readonly EditorialPost[], date: string, code: Code) =>
  posts.find((p) => !p.test && p.day === date && (p.rubric ?? DIGEST) === code);

function Slot({ code, minute, off, name, post, on, onPick }: { code: Code; minute: number; off: boolean; /** Под этим именем слот переезжает между днями. */ name: string; post?: EditorialPost; on: boolean; onPick: () => void }) {
  const { t } = useTranslation('admin');
  const state = post && (post.deleted ? t('editorial.remove.gone') : post.state === 'published' ? t('editorial.plan.out') : t(`editorial.state.${post.state}`));
  return (
    <div className={styles.slot} data-on={on || undefined} data-off={off || undefined} style={{ viewTransitionName: name }}>
      <span className={styles.time}>{post && <Dot {...dotOf(post.deleted ? 'superseded' : post.state)} />}{toClock(minute)}</span>
      <Button variant="row" aria-pressed={on} onClick={onPick}>{rubricLabel(t, code)}</Button>
      {(off || state) && <span className={styles.state}>{off ? t('editorial.plan.offShort') : state}</span>}
    </div>
  );
}

function Day({ day, date, schedule, plan, posts, place, onPick, inline }: BoardProps & { day: number; date: string }) {
  const { t } = useTranslation('admin');
  const { weekday, weekdayName, dayNumeric } = useFormat();
  const count = dayLoad(plan, day);
  const today = day === isoDay(schedule.today);
  const here = place?.day === day ? place.code : undefined;
  const slots = [
    ...(plan.digest ? [{ code: DIGEST as Code, minute: plan.digest.publish_minute, off: plan.digest.mode === 'manual', nth: day }] : []),
    // место рубрики среди её дней не меняется при переносе: по нему слот и узнаёт себя на новом дне
    ...onDay(plan, day).map((r) => ({ code: r.rubric as Code, minute: r.publish_minute, off: r.mode === 'manual', nth: r.weekdays.indexOf(day) })),
  ].sort((a, b) => a.minute - b.minute);
  const card = (code: Code | null) => inline !== undefined && <Reveal open={here === code}><div className={styles.inline}>{here === code && inline}</div></Reveal>;
  return (
    <section className={styles.day} aria-label={weekdayName(WEEK[day - 1]!.date)} data-today={today || undefined} data-past={date < schedule.today || undefined}>
      <header className={styles.head}>
        <h3>{weekday(WEEK[day - 1]!.date)} <span>{dayNumeric(date)}</span></h3>
        <span className={styles.count}>{t('editorial.plan.postsN', { count })}</span>
        <Progress className={styles.load} value={(count / schedule.day_load) * 100} tone={loadTone(count, schedule.day_load)} aria-label={t('editorial.plan.dayLoad', { count, norm: schedule.day_load })} />
      </header>
      {slots.map((s) => (
        <div key={s.code}>
          <Slot code={s.code} minute={s.minute} off={s.off} name={`slot-${s.code}-${s.nth}`} post={postOf(posts, date, s.code)} on={here === s.code} onPick={() => onPick({ day, code: s.code })} />
          {card(s.code)}
        </div>
      ))}
      <Button size="sm" variant="ghost" className={styles.add} aria-pressed={here === null} aria-label={t('editorial.plan.addTo', { day: weekdayName(WEEK[day - 1]!.date) })} onClick={() => onPick({ day, code: null })}><PlusIcon /></Button>
      {card(null)}
    </section>
  );
}

/** Неделя канала по дням: что и когда выходит, что уже вышло и чего ждёт. Рубрика, перенесённая на другой день, переезжает туда на глазах. */
export function WeekBoard(props: BoardProps) {
  const { t } = useTranslation('admin');
  const dates = weekDates(props.schedule.today);
  // дни друг под другом: начинаем с сегодняшнего, прошедшие уходят в конец
  const today = isoDay(props.schedule.today);
  const days = props.inline === undefined ? WEEK : [...WEEK.slice(today - 1), ...WEEK.slice(0, today - 1)];
  return (
    <div className={styles.board} role="group" aria-label={t('editorial.plan.days')}>
      {days.map(({ iso }) => <Day key={iso} day={iso} date={dates[iso - 1]!} {...props} />)}
    </div>
  );
}
