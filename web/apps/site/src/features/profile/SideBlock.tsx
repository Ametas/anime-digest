import { useTranslation } from '@anime-hub/i18n';
import { Bars, Panel } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import type { Profile } from './hooks';
import styles from './Blocks.module.css';

/** Боковая колонка: слот `top` (достижения), жанры и, у друга, что именно он вам открыл. */
export function SideBlock({ profile: p, genresAside, top }: { profile: Profile; genresAside?: ReactNode; top?: ReactNode }) {
  const { t } = useTranslation('site');
  const showsLevel = !p.is_self;
  if (p.genres.length === 0 && !showsLevel && !top) return null;
  return (
    <div className={styles.side}>
      {top}
      {p.genres.length > 0 && (
        <Panel title={t('profile.genres')} aside={genresAside} flow>
          <Bars aria-label={t('profile.genres')} items={p.genres.map((g) => ({ key: g.name, label: g.name, value: g.percent, valueLabel: `${g.percent}%` }))} max={100} />
        </Panel>
      )}
      {showsLevel && (
        <Panel title={t('profile.access.title')} flow>
          <p>{t('profile.access.shows', { name: p.name, level: t(`friends.level.${p.access}`).toLowerCase() })}</p>
          <p className={styles.meta}>{t('profile.access.note')}</p>
        </Panel>
      )}
    </div>
  );
}
