import type { ReactNode } from 'react';
import styles from './ChipRow.module.css';

/** Ряд чипов-фильтров: группа с подписью для скринридера, чипы с промежутками, переносятся на узкой ширине. Только админка. */
export function ChipRow({ label, children }: { label: string; children: ReactNode }) {
  return <div role="group" aria-label={label} className={styles.row}>{children}</div>;
}
