import * as RadixProgress from '@radix-ui/react-progress';
import clsx from 'clsx';
import styles from './Progress.module.css';

export interface ProgressProps {
  /** Доля от 0 до 100. */
  value: number;
  tone?: 'normal' | 'warn' | 'bad';
  /** Что измеряет полоса (для скринридера). */
  'aria-label': string;
  className?: string;
}

/** Полоса прогресса и лимита: ширина анимируется transform, роль `progressbar` даёт Radix. */
export function Progress({ value, tone = 'normal', className, ...rest }: ProgressProps) {
  const v = Math.max(0, Math.min(100, value));
  return (
    <RadixProgress.Root className={clsx(styles.root, className)} value={v} aria-label={rest['aria-label']}>
      <RadixProgress.Indicator className={clsx(styles.bar, styles[tone])} style={{ transform: `translateX(-${100 - v}%)` }} />
    </RadixProgress.Root>
  );
}
