import clsx from 'clsx';
import type { HTMLAttributes, ReactNode } from 'react';
import styles from './Bars.module.css';

export interface BarItem {
  key: string;
  label: ReactNode;
  value: number;
  /** Подпись значения справа; по умолчанию само число. */
  valueLabel?: ReactNode;
}

export interface BarsProps extends Omit<HTMLAttributes<HTMLUListElement>, 'children'> {
  items: readonly BarItem[];
  /** Значение, которому соответствует полная полоса; по умолчанию наибольшее из `items`. */
  max?: number;
}

/** Горизонтальные столбики «подпись — полоса — значение». Полоса — украшение (скрыта от скринридера): смысл несут подпись и число. */
export function Bars({ items, max, className, ...rest }: BarsProps) {
  const top = max ?? Math.max(0, ...items.map((i) => i.value));
  return (
    <ul data-appear className={clsx(styles.bars, className)} {...rest}>
      {items.map((i) => (
        <li key={i.key} className={styles.row}>
          <span className={styles.label}>{i.label}</span>
          <span className={styles.track} aria-hidden="true">
            <span className={styles.fill} style={{ inlineSize: top > 0 ? `${Math.round((i.value / top) * 100)}%` : '0%' }} />
          </span>
          <span className={styles.value}>{i.valueLabel ?? i.value}</span>
        </li>
      ))}
    </ul>
  );
}
