import type { ReactNode } from 'react';
import styles from './Cluster.module.css';

/** Несколько значков и кнопок в одной ячейке или строке: в ряд с промежутками, на узкой ширине переносятся, не наезжая друг на друга. Только админка. */
export function Cluster({ children }: { children: ReactNode }) {
  return <span className={styles.cluster}>{children}</span>;
}
