import { Skeleton } from './Skeleton';
import styles from './Skeletons.module.css';

/** Заглушка сетки плиток метрик: столько же плиток, той же формы, что и настоящие (`Stat`), чтобы экран не прыгал, когда придут данные. */
export function SkeletonTiles({ count = 4, compact, 'aria-label': label }: { count?: number; compact?: boolean; 'aria-label'?: string }) {
  return (
    <div className={compact ? `${styles.tiles} ${styles.dense}` : styles.tiles} role={label ? 'status' : undefined} aria-label={label}>
      {Array.from({ length: count }, (_, i) => (
        <div key={i} className={styles.tile}>
          <Skeleton width="55%" height="10px" />
          <Skeleton width="40%" height={compact ? '22px' : '32px'} />
        </div>
      ))}
    </div>
  );
}

/** Заглушка списка или таблицы: строки с разной длиной, чтобы не выглядела сеткой-«забором». */
export function SkeletonRows({ rows = 4, 'aria-label': label }: { rows?: number; 'aria-label'?: string }) {
  const widths = ['100%', '92%', '96%', '88%', '94%'];
  return (
    <div className={styles.rows} role={label ? 'status' : undefined} aria-label={label}>
      {Array.from({ length: rows }, (_, i) => <Skeleton key={i} width={widths[i % widths.length]} height="18px" />)}
    </div>
  );
}
