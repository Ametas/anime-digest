import { useTranslation } from '@anime-hub/i18n';
import { Skeleton } from '@anime-hub/ui';
import styles from './SearchScreen.module.css';

/** Пока идёт поиск: «Ищем…» с бегущими точками и пять строк-заглушек с разной шириной (форма будущей выдачи). */
export function SearchSkeleton() {
  const { t } = useTranslation('site');
  return (
    <div>
      <p role="status" className={styles.count}>{t('search.loading')}<span className={styles.dots} aria-hidden="true"><i>.</i><i>.</i><i>.</i></span></p>
      <ul className={styles.skeletons}>
        {Array.from({ length: 5 }, (_, i) => (
          <li key={i} className={styles.skRow}>
            <Skeleton shape="cover" width="56px" />
            <div className={styles.skText}>
              <Skeleton width={`${46 + ((i * 17) % 38)}%`} height="14px" />
              <Skeleton width={`${28 + ((i * 11) % 24)}%`} height="10px" />
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}
