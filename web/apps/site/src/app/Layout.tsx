import { resetRise, useEnterAnimation } from '@anime-hub/ui';
import { useState } from 'react';
import { Outlet, useLocation } from 'react-router';
import { TitleSheetHost } from '../features/diary';
import { LookEffects } from '../features/look';
import { SessionGate } from '../features/session';
import styles from './Layout.module.css';
import { Rail } from './Rail';
import { SettingsHost } from './SettingsHost';

/** Каркас всех экранов за сессией: капсула навигации и экран. Выход и имя — в настройках. */
export function Layout() {
  const path = useLocation().pathname;
  const [seen, setSeen] = useState<string | null>(null);
  // очередь появления блоков нового экрана начинается с нуля до того, как они смонтируются
  if (seen !== path) {
    setSeen(path);
    resetRise();
  }
  useEnterAnimation(path);
  return (
    <SessionGate>
      <LookEffects />
      <Rail />
      <TitleSheetHost />
      <SettingsHost />
      <div className={styles.main}>
        <div className={styles.wrap}>
          <Outlet />
        </div>
      </div>
    </SessionGate>
  );
}
