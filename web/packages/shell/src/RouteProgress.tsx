import { SkeletonRows } from '@anime-hub/ui';
import { useTranslation } from '@anime-hub/i18n';
import { Outlet, useNavigation } from 'react-router';
import styles from './RouteProgress.module.css';

/**
 * Тонкая полоса сверху, пока открывается экран (подгружается его код или данные маршрута): без неё после нажатия не видно, что что-то происходит.
 * Появляется не сразу (через 150 мс), чтобы быстрые переходы не мигали.
 */
function ProgressBar() {
  const { t } = useTranslation();
  const busy = useNavigation().state !== 'idle';
  return busy ? <div role="progressbar" aria-label={t('loading')} aria-busy="true" className={styles.bar}><span className={styles.run} /></div> : null;
}

/** Корень маршрутов: полоса прогресса над текущим экраном. */
export function RootShell() {
  return (
    <>
      <ProgressBar />
      <Outlet />
    </>
  );
}

/** Что видно, пока первый экран грузит код и данные: строки-заглушки вместо пустой страницы. */
export function PageFallback() {
  const { t } = useTranslation();
  return (
    <div className={styles.fallback}>
      <SkeletonRows rows={6} aria-label={t('loading')} />
    </div>
  );
}
