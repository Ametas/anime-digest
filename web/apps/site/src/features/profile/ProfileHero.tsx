import { useTranslation } from '@anime-hub/i18n';
import { Badge, ScheduleIcon } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { type Media, wordsFor } from '../media';
import type { Profile } from './hooks';
import { initialOf } from './model';
import styles from './ProfileHero.module.css';

/** Итоги строкой поверх обложки: пять чисел вместо плиток `Stat`, у которых своя подложка и рамка. */
function Totals({ stats: s, media, self }: { self: boolean; stats: NonNullable<Profile['stats']>; media: Media }) {
  const { t, i18n } = useTranslation('site');
  const number = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 });
  const context = wordsFor(media);
  return (
    <dl className={styles.stats} aria-label={t('profile.stats.label')}>
      {(['titles', 'completed', 'watching', 'episodes'] as const).map((key) => (
        <div key={key}><dt>{key === 'watching' && self ? t('profile.current', { context }) : t(`profile.stats.${key}`, { context })}</dt><dd>{number.format(s[key])}</dd></div>
      ))}
      {s.average_rating != null && (
        <div title={t('profile.stats.rated', { count: s.rated ?? 0 })}>
          <dt>{t('profile.stats.average')}</dt>
          <dd data-average="">{number.format(s.average_rating)}</dd>
        </div>
      )}
    </dl>
  );
}

interface HeroProps {
  profile: Profile;
  media: Media;
  actions?: ReactNode;
  pinned?: ReactNode;
  statsHidden?: boolean;
  preview?: boolean;
}

/** Обложка профиля: аватар, имя, итоги, слот закреплённых наград (`pinned`) и кнопки (`actions` — у своего профиля). */
export function ProfileHero({ profile: p, media, actions, pinned, statsHidden, preview }: HeroProps) {
  const { t, i18n } = useTranslation('site');
  const since = new Intl.DateTimeFormat(i18n.language, { month: 'long', year: 'numeric' }).format(new Date(p.member_since));
  const Heading = p.is_self ? 'h1' : 'h2';
  return (
    <section className={styles.hero} aria-label={t('profile.hero')}>
      <div className={styles.identity}>
        <div className={styles.avatar} role="img" aria-label={t('profile.avatar', { name: p.name })}>
          <span>{initialOf(p.name)}</span>
        </div>
        <div className={styles.text}>
          <div className={styles.title}>
            <Heading className={styles.name}>{p.name}</Heading>
            {p.pro && <Badge tone="pro">{t('profile.pro')}</Badge>}
          </div>
          <div className={styles.since}><ScheduleIcon />{t('profile.since', { date: since })}</div>
          {p.mutual_friends != null && p.mutual_friends > 0 && <span>{t('profile.mutual', { count: p.mutual_friends })}</span>}
          {pinned}
        </div>
      </div>
      {actions && <div className={styles.actions}>{actions}</div>}
      {p.stats && <Totals stats={p.stats} media={media} self={p.is_self && !preview} />}
      {p.stats && statsHidden && <small>{t('profile.stats.label')} · {t('profile.hiddenFromFriends')}</small>}
    </section>
  );
}
