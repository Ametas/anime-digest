import type { ReactNode } from 'react';
import styles from './CompareTable.module.css';

export interface CompareColumn {
  key: string;
  label: ReactNode;
  /** Выделить столбец (свой тариф). */
  highlight?: boolean;
}

export interface CompareRow {
  key: string;
  label: ReactNode;
  /** Ячейки в порядке столбцов. */
  cells: readonly ReactNode[];
}

export interface CompareTableProps {
  /** Подпись в левом верхнем углу («Возможность»). */
  corner: ReactNode;
  columns: readonly CompareColumn[];
  rows: readonly CompareRow[];
  /** Название таблицы для скринридера. */
  'aria-label': string;
}

/** Таблица сравнения «возможность × столбцы» (тарифы). Единственная `<table>` проекта для сравнения; прокручивается по горизонтали на узком экране. */
export function CompareTable({ corner, columns, rows, ...rest }: CompareTableProps) {
  return (
    <div className={styles.wrap}>
      <table className={styles.table} aria-label={rest['aria-label']}>
        <thead>
          <tr>
            <th scope="col" className={styles.corner}>{corner}</th>
            {columns.map((c) => <th key={c.key} scope="col" className={c.highlight ? `${styles.head} ${styles.hl}` : styles.head}>{c.label}</th>)}
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r.key}>
              <th scope="row" className={styles.rowhead}>{r.label}</th>
              {r.cells.map((cell, i) => <td key={columns[i]?.key ?? i} className={columns[i]?.highlight ? styles.hl : undefined}>{cell}</td>)}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
