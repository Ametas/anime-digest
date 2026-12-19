import { useTranslation } from '@anime-hub/i18n';
import { Skeleton, SkeletonGroup } from '@anime-hub/ui';
import styles from './StatsScreen.module.css';

/** Высота плиток статистики в заглушке: главная плитка и кольцо ниже графиков. */
const BLOCKS: { cls: keyof typeof styles; height: string }[] = [
  { cls: 'episodes', height: '11rem' },
  { cls: 'streak', height: '11rem' },
  { cls: 'rating', height: '11rem' },
  { cls: 'activity', height: '12rem' },
  { cls: 'dynamics', height: '16rem' },
  { cls: 'statuses', height: '16rem' },
  { cls: 'genres', height: '14rem' },
  { cls: 'ratings', height: '14rem' },
];

/** Заглушка статистики в той же сетке: главная плитка, серия, кольцо оценки, активность и графики — на своих местах и своей высоты. */
export function StatsSkeleton() {
  const { t } = useTranslation('site');
  return (
    <SkeletonGroup className={styles.grid} aria-label={t('stats.loading')}>
      {BLOCKS.map((b) => <Skeleton key={b.cls} width="100%" height={b.height} className={`${styles[b.cls]} ${styles.skBlock}`} />)}
    </SkeletonGroup>
  );
}
