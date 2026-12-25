import { useTranslation } from '@anime-hub/i18n';
import { Badge, Stat } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { type Media, wordsFor } from '../media';
import { ActivityBlock } from './ActivityBlock';
import { FavoritesBlock } from './FavoritesBlock';
import type { Profile, ProfileBlock } from './hooks';
import { ProfileHero } from './ProfileHero';
import { SideBlock } from './SideBlock';
import { WatchingBlock } from './WatchingBlock';
import styles from './Profile.module.css';

/**
 * Места под содержимое других фич (страница собирает, профиль их не импортирует): `achievements` — полка достижений
 * сверху боковой колонки, `pinned` — закреплённые в шапке. Слот получает данные из ответа профиля; нет данных или слота — ничего не рисуется.
 */
export interface ProfileSlots {
  /** Полка достижений: получает данные полки из ответа профиля, когда они есть (у друга только если открыты). */
  achievements?: (shelf: NonNullable<Profile['achievements']>, self: boolean) => ReactNode;
  /** Закреплённые достижения в шапке. */
  pinned?: (shelf: NonNullable<Profile['achievements']>, self: boolean) => ReactNode;
}

/**
 * Профиль человека (свой или друга) по макету: шапка, плитки итогов, «в просмотре», любимое, недавнее, боковая колонка.
 * Блоки приходят от API ровно по правам зрителя: закрытого блока в данных нет, и он не рисуется.
 * Раскладка зависит от ширины самого профиля, а не окна (контейнерные запросы в `Profile.module.css`): узкая — одна колонка,
 * средняя — основная и боковая, широкая — три колонки, плитки итогов уходят в шапку.
 */
export function ProfileView({ profile: p, media, hidden, actions, slots }: { profile: Profile; media: Media; hidden?: ReadonlySet<ProfileBlock>; actions?: ReactNode; slots?: ProfileSlots }) {
  const { t, i18n } = useTranslation('site');
  const number = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 });
  // на своей странице блок, скрытый от друзей, помечен
  const mark = (b: ProfileBlock) => (hidden?.has(b) ? <Badge tone="off">{t('profile.hiddenFromFriends')}</Badge> : undefined);
  const s = p.stats;
  const context = wordsFor(media);
  return (
    <div className={styles.root}>
      <div className={styles.page}>
        <ProfileHero profile={p} actions={actions} pinned={p.achievements && slots?.pinned?.(p.achievements, p.is_self)} />
        {p.access === 'none' && <p className={styles.closed}>{t('profile.closed')}</p>}
        {s && (
          <section className={styles.stats} aria-label={t('profile.stats.label')}>
            <Stat label={t('profile.stats.titles')} value={number.format(s.titles)} />
            <Stat label={t('profile.stats.completed', { context })} value={number.format(s.completed)} />
            <Stat label={t('profile.stats.watching', { context })} value={number.format(s.watching)} />
            <Stat label={t('profile.stats.episodes', { context })} value={number.format(s.episodes)} />
            {s.average_rating != null && <Stat tone="fill" label={t('profile.stats.average')} value={number.format(s.average_rating)} hint={t('profile.stats.rated', { count: s.rated ?? 0 })} />}
          </section>
        )}
        {s && hidden?.has('stats') && <p className={styles.note}>{t('profile.hiddenFromFriends')}: {t('profile.stats.label').toLowerCase()}</p>}
        <div className={styles.cols}>
          {p.watching.length > 0 && <div className={styles.watching}><WatchingBlock items={p.watching} aside={mark('watching')} /></div>}
          {p.favorites.length > 0 && <div className={styles.favorites}><FavoritesBlock items={p.favorites} aside={mark('favorites')} /></div>}
          {p.activity.length > 0 && <div className={styles.activity}><ActivityBlock items={p.activity} aside={mark('activity')} /></div>}
          <div className={styles.aside}><SideBlock profile={p} genresAside={mark('genres')} top={p.achievements && slots?.achievements?.(p.achievements, p.is_self)} /></div>
        </div>
      </div>
    </div>
  );
}
