import { useTranslation } from '@anime-hub/i18n';
import { Skeleton, SkeletonGroup, SkeletonList, SkeletonText, SkeletonTiles } from '@anime-hub/ui';
import styles from './TitleSheet.module.css';

/** Заглушка шторки тайтла в её раскладке: широкая обложка, плитки фактов, панель записи и раздел с текстом. */
export function TitleSheetSkeleton() {
  const { t } = useTranslation('site');
  return (
    <SkeletonGroup className={styles.sheet} aria-label={t('diary.loading')}>
      <div className={styles.aside}>
        <div className={styles.hero}><Skeleton width="100%" height="100%" /></div>
      </div>
      <SkeletonTiles count={4} compact />
      <Skeleton width="100%" height="9.5rem" />
      <div>
        <Skeleton width="7rem" height="10px" />
        <SkeletonText lines={3} className={styles.skGap} />
      </div>
    </SkeletonGroup>
  );
}

/** Заглушка шторки франшизы: строка «в дневнике N из M», список тайтлов обложками и кнопка «Добавить весь состав». */
export function FranchiseSheetSkeleton() {
  const { t } = useTranslation('site');
  return (
    <SkeletonGroup className={styles.sheet} aria-label={t('diary.loading')}>
      <Skeleton width="40%" height="12px" />
      <SkeletonList rows={5} thumb="cover" />
      <Skeleton width="12rem" height="40px" className={styles.skPill} />
    </SkeletonGroup>
  );
}
