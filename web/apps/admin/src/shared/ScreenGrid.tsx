import type { ReactNode } from 'react';
import styles from './ScreenGrid.module.css';

/** Панели раздела в несколько колонок (сколько влезет, колонка не уже 24rem): на широком экране обзор виден целиком, без длинной ленты. Только админка. */
export function ScreenGrid({ children }: { children: ReactNode }) {
  return <div className={styles.grid}>{children}</div>;
}
