import clsx from 'clsx';
import type { HTMLAttributes, ReactNode } from 'react';
import styles from './Stat.module.css';

export interface StatProps extends HTMLAttributes<HTMLDivElement> {
  label: ReactNode;
  value: ReactNode;
  hint?: ReactNode;
}

/** Плитка метрики: подпись, крупное число, пояснение. */
export function Stat({ label, value, hint, className, ...rest }: StatProps) {
  return (
    <div className={clsx(styles.stat, className)} {...rest}>
      <span className={styles.label}>{label}</span>
      <strong className={styles.value}>{value}</strong>
      {hint && <span className={styles.hint}>{hint}</span>}
    </div>
  );
}
