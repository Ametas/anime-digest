import { useTranslation } from '@anime-hub/i18n';
import { Skeleton, SkeletonCards, SkeletonGroup, SkeletonText, SkeletonTiles } from '@anime-hub/ui';
import styles from './TitleScreen.module.css';

/** Заглушка панели записи дневника: та же ширина и высота, что у компактной панели (статус, серии, оценка). */
export function EntryPanelSkeleton() {
  return <Skeleton width="100%" height="9.5rem" className={styles.entrySkeleton} />;
}

/**
 * Заглушка страницы тайтла в её же раскладке: крошки, обложка слева, название, плитки фактов и запись дневника справа, ниже описание
 * с подробностями и лента карточек. Страница не прыгает, когда придут данные.
 */
export function TitleSkeleton() {
  const { t } = useTranslation('site');
  return (
    <SkeletonGroup className={styles.page} aria-label={t('titlePage.loading')}>
      <div className={styles.hero}>
        <Skeleton width="11rem" height="12px" />
        <div className={styles.top}>
          <div className={styles.poster}><Skeleton width="100%" height="100%" /></div>
          <div className={styles.info}>
            <div className={styles.names}>
              <Skeleton width="62%" height="2.75rem" />
              <Skeleton width="34%" height="14px" />
            </div>
            <SkeletonTiles count={4} compact />
            <EntryPanelSkeleton />
          </div>
        </div>
      </div>
      <div className={styles.grid}>
        <div className={styles.main}>
          <div className={styles.sec}>
            <Skeleton width="8rem" height="18px" />
            <SkeletonText lines={4} />
          </div>
        </div>
        <div className={styles.side}>
          <div className={styles.sec}>
            <Skeleton width="9rem" height="18px" />
            <SkeletonText lines={5} />
          </div>
        </div>
      </div>
      <div className={styles.rail}>
        <Skeleton width="12rem" height="18px" />
        <SkeletonCards count={7} rail />
      </div>
    </SkeletonGroup>
  );
}
