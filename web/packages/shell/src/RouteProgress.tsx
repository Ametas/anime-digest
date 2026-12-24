import { SkeletonRows } from '@anime-hub/ui';
import { useTranslation } from '@anime-hub/i18n';
import { useEffect, useState } from 'react';
import { Outlet, useNavigation } from 'react-router';
import { recoverStuck, STUCK_MS } from './chunkRecovery';
import { ErrorScreen } from './RouteError';
import styles from './RouteProgress.module.css';

/**
 * Тонкая полоса сверху, пока открывается экран (подгружается его код или данные маршрута): без неё после нажатия не видно, что что-то происходит.
 * Появляется не сразу (через 150 мс), чтобы быстрые переходы не мигали. Бесконечной не бывает: через `STUCK_MS` чиним зависший файл, а если это уже
 * делали только что, показываем сообщение.
 */
function ProgressBar() {
  const { t } = useTranslation();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let left = false;
    const timer = window.setTimeout(() => void recoverStuck().then((reloading) => { if (!left && !reloading) setFailed(true); }), STUCK_MS);
    return () => { left = true; window.clearTimeout(timer); };
  }, []);
  if (failed) return <ErrorScreen />;
  return <div role="progressbar" aria-label={t('loading')} aria-busy="true" className={styles.bar}><span className={styles.run} /></div>;
}

/** Корень маршрутов: полоса прогресса над текущим экраном. */
export function RootShell() {
  const { state, location } = useNavigation();
  return (
    <>
      {/* ключ: новый переход начинает отсчёт заново */}
      {state !== 'idle' && <ProgressBar key={location.key} />}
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
