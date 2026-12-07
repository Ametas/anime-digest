import { useTranslation } from '@anime-hub/i18n';
import type { components } from '@anime-hub/api/site';
import { useState } from 'react';
import { useProfile } from '../session';
import styles from './TitleSheet.module.css';

type Upcoming = components['schemas']['UpcomingEpisode'];

const DAY = 86_400_000;

/**
 * Расписание выходов в шторке: ближайшая серия (дата Shikimori) и следующие по неделе (прогноз, помечен). Время — в поясе пользователя.
 * Серий вперёд нет (тайтл вышел целиком или даты нет) — блока нет.
 */
export function UpcomingEpisodes({ items = [], className }: { items?: readonly Upcoming[]; className?: string }) {
  const { t, i18n } = useTranslation('site');
  const profile = useProfile();
  const [now] = useState(() => Date.now());
  // без пояса профиля день не определить: пояс браузера мог бы показать чужой день
  const timeZone = profile.data?.timezone;
  if (items.length === 0 || !timeZone) return null;
  const when = new Intl.DateTimeFormat(i18n.language, { timeZone, weekday: 'short', day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
  const relative = new Intl.RelativeTimeFormat(i18n.language, { numeric: 'auto' });
  const hasEstimate = items.some((i) => i.estimated);
  return (
    <section className={className} aria-label={t('diary.upcoming.title')}>
      <h4>{t('diary.upcoming.title')}</h4>
      <ol className={styles.upcoming}>
        {items.map((item) => {
          const days = Math.round((Date.parse(item.at) - now) / DAY);
          return (
            <li key={item.episode} data-estimated={item.estimated || undefined}>
              <b>{t('diary.upcoming.episode', { n: item.episode })}</b>
              <time dateTime={item.at}>{when.format(new Date(item.at))}</time>
              <span className={styles.pc}>{item.estimated ? t('diary.upcoming.estimated') : relative.format(days, 'day')}</span>
            </li>
          );
        })}
      </ol>
      {hasEstimate && <p className={styles.pc}>{t('diary.upcoming.note')}</p>}
    </section>
  );
}
