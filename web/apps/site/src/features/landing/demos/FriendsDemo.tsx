import { useTranslation } from '@anime-hub/i18n';
import type { CSSProperties } from 'react';
import styles from '../Demos.module.css';

interface Friend { name: string; what: string; score: string }

/** Друзья и их оценки: имена и тайтлы — пример из переводов. */
export function FriendsDemo() {
  const { t } = useTranslation('site');
  const friends = t('landing.features.friends.items', { returnObjects: true }) as Friend[];
  return (
    <div className={styles.stack}>
      <ul className={styles.rows}>
        {friends.map((f, i) => (
          <li key={f.name} className={styles.row} style={{ '--i': i } as CSSProperties}>
            <span className={styles.ava} data-tone={i % 3} aria-hidden="true">{f.name.charAt(0)}</span>
            <div className={styles.rowText}>
              <b>{f.name}</b>
              <small>{f.what}</small>
            </div>
            <b className={styles.score}>{f.score}</b>
          </li>
        ))}
      </ul>
      <p className={styles.sample}>{t('landing.features.sample')}</p>
    </div>
  );
}
