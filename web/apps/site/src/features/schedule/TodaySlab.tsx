import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, OverlayButton, useRise } from '@anime-hub/ui';
import { Link } from 'react-router';
import { TitleCover, useOpenTitle } from '../diary';
import { useSchedule, useToday } from './hooks';
import { episodeLabel } from './model';
import styles from './TodaySlab.module.css';

/** Блок «Сегодня выходит» (рядом с «Продолжить» в дневнике): серии сегодняшнего дня и ссылка на всю неделю. */
export function TodaySlab() {
  const now = useToday();
  if (!now) return null;
  return <Today today={now.today} timeZone={now.timeZone} />;
}

function Today({ today, timeZone }: { today: string; timeZone: string }) {
  const { t } = useTranslation('site');
  const { time } = useFormat();
  const rise = useRise();
  const { openTitle } = useOpenTitle();
  const schedule = useSchedule(today, today);
  const items = schedule.data?.days.find((d) => d.date === today)?.items ?? [];
  const title = t('schedule.todayTitle');
  return (
    <section {...rise} data-snow className={styles.slab} aria-label={title}>
      <h3>{title}</h3>
      {schedule.isPending ? <p role="status">{t('schedule.loading')}</p>
        : schedule.isError ? <p role="alert">{t('schedule.error')}</p>
        : items.length === 0 ? <p>{t('schedule.emptyToday')}</p>
        : (
          <ul className={styles.today}>
            {items.map((item) => (
              <li key={`${item.kind}:${item.title.id}:${item.episode}`}>
                <time dateTime={item.at}>{item.precision === 'exact' ? time(item.at, timeZone) : t('schedule.allDay')}</time>
                <div className={styles.thumb}>
                  <TitleCover title={item.title} bare />
                  <OverlayButton aria-label={item.title.name} aria-hidden tabIndex={-1} onClick={() => openTitle(item.title.id)} />
                </div>
                <div>
                  <Button variant="link" className={styles.link} title={item.title.name} onClick={() => openTitle(item.title.id)}>{item.title.name}</Button>
                  <small>{[t('schedule.episode', { episode: episodeLabel(item.episode) }), item.kind === 'dub_ru' && t('schedule.dub'), item.status && t('schedule.inDiaryShort')].filter(Boolean).join(' · ')}</small>
                </div>
              </li>
            ))}
          </ul>
        )}
      {schedule.data?.approximate && <p role="note" className={styles.note}>{t('schedule.approximate')}</p>}
      <div className={styles.more}>
        <Button asChild size="sm"><Link to="/schedule">{items.length > 0 ? t('schedule.weekLink') : t('schedule.title')}</Link></Button>
      </div>
    </section>
  );
}
