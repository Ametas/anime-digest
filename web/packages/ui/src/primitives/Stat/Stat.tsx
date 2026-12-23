import clsx from 'clsx';
import type { HTMLAttributes, ReactNode } from 'react';
import { useRise } from '../../hooks/useRise';
import styles from './Stat.module.css';

export interface StatProps extends HTMLAttributes<HTMLDivElement> {
  label: ReactNode;
  value: ReactNode;
  hint?: ReactNode;
  /** Заливка плитки: обычная, глубокая (`deep`) или акцентная (`fill`, текст светлый). */
  tone?: 'plain' | 'deep' | 'fill';
  /** Огромное число (главная плитка экрана). */
  hero?: boolean;
  /** Плотная плитка (админка): меньше отступы и число. */
  compact?: boolean;
}

/** Плитка метрики: подпись, крупное число, пояснение. */
export function Stat({ label, value, hint, tone = 'plain', hero, compact, className, ...rest }: StatProps) {
  const rise = useRise();
  return (
    <div {...rise} data-snow data-glass={tone === 'plain' || undefined} className={clsx(styles.stat, tone !== 'plain' && styles[tone], hero && styles.hero, compact && styles.compact, className)} {...rest}>
      <span className={styles.label}>{label}</span>
      <strong className={styles.value}>{value}</strong>
      {hint && <span className={styles.hint}>{hint}</span>}
    </div>
  );
}
