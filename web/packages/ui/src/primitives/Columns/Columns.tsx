import clsx from 'clsx';
import type { HTMLAttributes, ReactNode } from 'react';
import styles from './Columns.module.css';

export interface ColumnItem {
  key: string;
  label: ReactNode;
  value: number;
  /** Подпись значения над столбиком; по умолчанию само число. */
  valueLabel?: ReactNode;
}

export interface ColumnsProps extends Omit<HTMLAttributes<HTMLUListElement>, 'children'> {
  items: readonly ColumnItem[];
  /** Подсветить последний столбик (текущий период). */
  highlightLast?: boolean;
  /** Невысокий график без видимых подписей (рядом с крупным числом): числа и дни читает только скринридер. */
  bare?: boolean;
}

/** Вертикальные столбики: число над столбиком, подпись под ним. Высота — украшение, смысл несут число и подпись. */
export function Columns({ items, highlightLast, bare, className, ...rest }: ColumnsProps) {
  const top = Math.max(0, ...items.map((i) => i.value));
  return (
    <ul data-appear className={clsx(styles.columns, bare && styles.bare, className)} {...rest}>
      {items.map((i, n) => (
        <li key={i.key} style={{ '--k': n } as React.CSSProperties} className={highlightLast && n === items.length - 1 ? `${styles.col} ${styles.last}` : styles.col}>
          <span className={styles.value}>{i.valueLabel ?? i.value}</span>
          <span className={styles.bar} aria-hidden="true" style={{ '--v': top > 0 ? Math.max(0.02, Math.round((i.value / top) * 100) / 100) : 0.02 } as React.CSSProperties} />
          <span className={styles.label}>{i.label}</span>
        </li>
      ))}
    </ul>
  );
}
