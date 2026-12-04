import { Outlet } from 'react-router';
import { TitleSheetHost } from '../features/diary';
import { LookEffects } from '../features/look';
import { SessionGate } from '../features/session';
import styles from './Layout.module.css';
import { Rail } from './Rail';

/** Каркас всех экранов за сессией: капсула навигации и экран. Выход и имя — в настройках. */
export function Layout() {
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
