import clsx from 'clsx';
import type { HTMLAttributes, ReactNode } from 'react';
import styles from './Stat.module.css';

export interface StatProps extends HTMLAttributes<HTMLDivElement> {
  label: ReactNode;
  value: ReactNode;
  hint?: ReactNode;
  /** Заливка плитки: обычная, глубокая (`deep`) или акцентная (`fill`, текст светлый). */
  tone?: 'plain' | 'deep' | 'fill';
  /** Огромное число (главная плитка экрана). */
  hero?: boolean;
}

/** Плитка метрики: подпись, крупное число, пояснение. */
export function Stat({ label, value, hint, tone = 'plain', hero, className, ...rest }: StatProps) {
  return (
    <div data-snow className={clsx(styles.stat, tone !== 'plain' && styles[tone], hero && styles.hero, className)} {...rest}>
      <span className={styles.label}>{label}</span>
      <strong className={styles.value}>{value}</strong>
      {hint && <span className={styles.hint}>{hint}</span>}
    </div>
  );
}
