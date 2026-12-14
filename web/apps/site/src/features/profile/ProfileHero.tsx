import { useTranslation } from '@anime-hub/i18n';
import { Badge } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import type { Profile } from './hooks';
import { initialOf } from './model';
import styles from './ProfileHero.module.css';

/** Шапка профиля: аватар (кольцо — место под сторис команды), имя, метки, слот закреплённых достижений (`pinned`) и кнопки (`actions` — у своего профиля). */
export function ProfileHero({ profile: p, actions, pinned }: { profile: Profile; actions?: ReactNode; pinned?: ReactNode }) {
  const { t, i18n } = useTranslation('site');
  const since = new Intl.DateTimeFormat(i18n.language, { month: 'long', year: 'numeric' }).format(new Date(p.member_since));
  return (
    <section className={styles.hero} aria-label={t('profile.hero')}>
      <div className={styles.avatar} role="img" aria-label={t('profile.avatar', { name: p.name })}>
        <span>{initialOf(p.name)}</span>
      </div>
      <div className={styles.text}>
        <div className={styles.title}>
          <h2 className={styles.name}>{p.name}</h2>
          {p.pro && <Badge tone="lav">{t('profile.pro')}</Badge>}
        </div>
        <ul className={styles.chips}>
          <li>{t('profile.since', { date: since })}</li>
          {p.mutual_friends != null && p.mutual_friends > 0 && <li>{t('profile.mutual', { count: p.mutual_friends })}</li>}
          {p.genres.slice(0, 3).map((g) => <li key={g.name}>{g.name}</li>)}
        </ul>
        {pinned && <div className={styles.pinned}>{pinned}</div>}
        {actions && <div className={styles.actions}>{actions}</div>}
      </div>
    </section>
  );
}
