import type { ReactNode } from 'react';
import styles from './Tiles.module.css';

/** Сетка плиток метрик: колонки подстраиваются под ширину, плитки не сжимаются уже минимума. Только админка (в `ui` её нет). */
export function Tiles({ children }: { children: ReactNode }) {
  return <div className={styles.tiles}>{children}</div>;
}
