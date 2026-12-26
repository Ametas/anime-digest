import * as RadixProgress from '@radix-ui/react-progress';
import clsx from 'clsx';
import { useEffect, useState } from 'react';
import { reducedMotion } from '../../hooks/useReducedMotion';
import styles from './Progress.module.css';

export interface ProgressProps {
  /** Доля от 0 до 100. */
  value: number;
  /** Начало выделенного отрезка, 0–100: то, что раньше него, закрашено бледнее (например, главы прошлых сезонов). */
  from?: number;
  tone?: 'normal' | 'warn' | 'bad';
  /** Что измеряет полоса (для скринридера). */
  'aria-label': string;
  className?: string;
}

/** Полоса прогресса и лимита: ширина анимируется transform, роль `progressbar` даёт Radix. */
export function Progress({ value, from = 0, tone = 'normal', className, ...rest }: ProgressProps) {
  const target = Math.max(0, Math.min(100, value));
  // при появлении полоса растёт от нуля (в следующем кадре), а не возникает сразу заполненной
  const [grown, setGrown] = useState(reducedMotion());
  useEffect(() => { const raf = requestAnimationFrame(() => setGrown(true)); return () => cancelAnimationFrame(raf); }, []);
  const v = grown ? target : 0;
  const before = Math.max(0, Math.min(v, from));
  return (
    <RadixProgress.Root className={clsx(styles.root, className)} value={v} aria-label={rest['aria-label']}>
      <RadixProgress.Indicator data-ambient="" className={clsx(styles.bar, styles[tone])} style={{ transform: `translateX(-${100 - v}%)` }} />
      {from > 0 && <span className={styles.before} style={{ transform: `translateX(-${100 - before}%)` }} aria-hidden="true" />}
    </RadixProgress.Root>
  );
}
