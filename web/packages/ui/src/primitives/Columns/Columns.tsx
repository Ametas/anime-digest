import type { HTMLAttributes, ReactNode } from 'react';
import styles from './Columns.module.css';

export interface ColumnItem {
  key: string;
  label: ReactNode;
  value: number;
}

export interface ColumnsProps extends Omit<HTMLAttributes<HTMLUListElement>, 'children'> {
  items: readonly ColumnItem[];
  /** Подсветить последний столбик (текущий период). */
  highlightLast?: boolean;
}

/** Вертикальные столбики: число над столбиком, подпись под ним. Высота — украшение, смысл несут число и подпись. */
export function Columns({ items, highlightLast, className, ...rest }: ColumnsProps) {
  const top = Math.max(0, ...items.map((i) => i.value));
  return (
    <ul data-appear className={className ? `${styles.columns} ${className}` : styles.columns} {...rest}>
      {items.map((i, n) => (
        <li key={i.key} style={{ '--k': n } as React.CSSProperties} className={highlightLast && n === items.length - 1 ? `${styles.col} ${styles.last}` : styles.col}>
          <span className={styles.value}>{i.value}</span>
          <span className={styles.bar} aria-hidden="true" style={{ blockSize: top > 0 ? `${Math.max(2, Math.round((i.value / top) * 100))}%` : '2%' }} />
          <span className={styles.label}>{i.label}</span>
        </li>
      ))}
    </ul>
  );
}
