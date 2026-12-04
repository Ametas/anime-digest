import * as RadixProgress from '@radix-ui/react-progress';
import clsx from 'clsx';
import { useEffect, useState } from 'react';
import { reducedMotion } from '../../hooks/useReducedMotion';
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
  const target = Math.max(0, Math.min(100, value));
  // при появлении полоса растёт от нуля (в следующем кадре), а не возникает сразу заполненной
  const [grown, setGrown] = useState(reducedMotion());
  useEffect(() => { const raf = requestAnimationFrame(() => setGrown(true)); return () => cancelAnimationFrame(raf); }, []);
  const v = grown ? target : 0;
  return (
    <RadixProgress.Root className={clsx(styles.root, className)} value={v} aria-label={rest['aria-label']}>
      <RadixProgress.Indicator className={clsx(styles.bar, styles[tone])} style={{ transform: `translateX(-${100 - v}%)` }} />
    </RadixProgress.Root>
  );
}
