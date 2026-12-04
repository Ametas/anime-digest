import { resetRise } from '@anime-hub/ui';
import { useEffect, useState } from 'react';
import { Outlet, useLocation } from 'react-router';
import { TitleSheetHost } from '../features/diary';
import { LookEffects } from '../features/look';
import { SessionGate } from '../features/session';
import styles from './Layout.module.css';
import { Rail } from './Rail';

/** Каркас всех экранов за сессией: капсула навигации и экран. Выход и имя — в настройках. */
export function Layout() {
  const path = useLocation().pathname;
  const [seen, setSeen] = useState<string | null>(null);
  // очередь появления блоков нового экрана начинается с нуля до того, как они смонтируются
  if (seen !== path) {
    setSeen(path);
    resetRise();
  }
  useEffect(() => {
    // `data-enter` держит анимацию входа 1.6 с: блоки, пришедшие позже (подгрузка), уже не прыгают
    const root = document.documentElement;
    root.dataset.enter = '';
    const timer = window.setTimeout(() => root.removeAttribute('data-enter'), 1600);
    return () => window.clearTimeout(timer);
  }, [path]);
  return (
    <SessionGate>
      <LookEffects />
      <Rail />
      <TitleSheetHost />
      <div className={styles.main}>
        <div className={styles.wrap}>
          <Outlet />
        </div>
      </div>
    </SessionGate>
  );
}
