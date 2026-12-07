import clsx from 'clsx';
import type { HTMLAttributes } from 'react';
import styles from './Badge.module.css';

export interface BadgeProps extends HTMLAttributes<HTMLSpanElement> {
  /** Смысл плашки: статус (`ok`/`warn`/`bad`/`off`), тариф (`pro`) или метка записи (`lav`: «в дневнике: смотрю»), плашка поверх постера (`fill`: заливка акцентом, читается на любой картинке). */
  tone?: 'neutral' | 'ok' | 'warn' | 'bad' | 'off' | 'pro' | 'lav' | 'fill';
}

/** Плашка статуса и тарифа. Цвет несёт смысл, но не единственный носитель: текст остаётся в содержимом. */
export function Badge({ tone = 'neutral', className, ...rest }: BadgeProps) {
  return <span className={clsx(styles.badge, styles[tone], className)} {...rest} />;
}
