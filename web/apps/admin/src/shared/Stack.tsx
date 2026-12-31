import type { ReactNode } from 'react';
import styles from './Stack.module.css';

/** Панели друг под другом внутри колонки. Только админка. */
export function Stack({ children }: { children: ReactNode }) {
  return <div className={styles.stack}>{children}</div>;
}
