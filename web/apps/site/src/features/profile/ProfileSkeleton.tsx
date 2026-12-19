import { useTranslation } from '@anime-hub/i18n';
import { Skeleton, SkeletonCards, SkeletonGroup, SkeletonTiles } from '@anime-hub/ui';
import hero from './ProfileHero.module.css';
import styles from './Profile.module.css';

/** Заглушка профиля в его раскладке: шапка с аватаром и именем, плитки статистики, ряд обложек «Смотрит». `compact` — без плиток и обложек (профиль друга над дневником). */
export function ProfileSkeleton({ compact = false }: { compact?: boolean }) {
  const { t } = useTranslation('site');
  return (
    <SkeletonGroup className={styles.root} aria-label={t('profile.loading')}>
      <div className={styles.page}>
        <div className={hero.hero}>
          <div className={hero.avatar}><Skeleton width="100%" height="100%" className={hero.skRound} /></div>
          <div className={hero.text}>
            <Skeleton width="14rem" height="2rem" />
            <Skeleton width="20rem" height="12px" />
          </div>
        </div>
        {!compact && <SkeletonTiles count={4} compact />}
        {!compact && <SkeletonCards count={6} rail />}
      </div>
    </SkeletonGroup>
  );
}
