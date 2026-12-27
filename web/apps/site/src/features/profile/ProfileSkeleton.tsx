import { useTranslation } from '@anime-hub/i18n';
import { Skeleton, SkeletonCards, SkeletonGroup } from '@anime-hub/ui';
import hero from './ProfileHero.module.css';
import styles from './Profile.module.css';

/** Заглушка профиля в его раскладке: шапка с аватаром, именем и итогами, строка вкладок, ряд обложек «Смотрит». */
export function ProfileSkeleton() {
  const { t } = useTranslation('site');
  return (
    <SkeletonGroup className={styles.root} aria-label={t('profile.loading')}>
      <div className={styles.page}>
        <div className={hero.hero}>
          <div className={hero.identity}>
            <div className={hero.avatar}><Skeleton width="100%" height="100%" className={hero.skRound} /></div>
            <div className={hero.text}>
              <Skeleton width="100%" height="2rem" />
              <Skeleton width="80%" height="12px" />
            </div>
          </div>
          <Skeleton width="50%" height="50px" />
        </div>
        <div className={styles.toolbar}><Skeleton width="min(18rem, 60%)" height="44px" /></div>
        <SkeletonCards count={4} rail />
      </div>
    </SkeletonGroup>
  );
}
