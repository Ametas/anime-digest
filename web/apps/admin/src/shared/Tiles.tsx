import type { ReactNode } from 'react';
import styles from './Tiles.module.css';

/** Сетка плиток метрик: колонки подстраиваются под ширину, плитки не сжимаются уже минимума. `dense` — плотная сетка для обзора. Только админка (в `ui` её нет). */
export function Tiles({ children, dense }: { children: ReactNode; dense?: boolean }) {
  return <div data-appear className={dense ? `${styles.tiles} ${styles.dense}` : styles.tiles}>{children}</div>;
}
