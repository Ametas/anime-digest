import clsx from 'clsx';
import type { ReactNode } from 'react';
import styles from './DataTable.module.css';

export interface DataColumn {
  key: string;
  label: ReactNode;
  /** Числа и суммы: по правому краю, цифры одной ширины. */
  numeric?: boolean;
}

export interface DataRow {
  key: string;
  /** Ячейки в порядке столбцов. */
  cells: readonly ReactNode[];
  /** Приглушить строку (закрытая, возвращённая, выключенная запись). */
  dim?: boolean;
  /** Строка открывает запись целиком: в одной из ячеек лежит `Button variant="row"`, он растягивается на всю строку (клик в любом месте строки), строка подсвечивается по наведению. */
  open?: boolean;
}

export interface DataTableProps {
  columns: readonly DataColumn[];
  rows: readonly DataRow[];
  /** Название таблицы для скринридера. */
  'aria-label': string;
  /** Нижняя граница ширины: уже неё таблица прокручивается по горизонтали, а не сжимается. */
  minWidth?: number;
  className?: string;
}

/** Таблица записей: заголовки столбцов, строки с ячейками, прокрутка по горизонтали на узком экране. Для сравнения «возможность × столбцы» есть `CompareTable`. */
export function DataTable({ columns, rows, minWidth = 520, className, ...rest }: DataTableProps) {
  return (
    <div data-appear className={clsx(styles.wrap, className)}>
      <table className={styles.table} style={{ minWidth }} aria-label={rest['aria-label']}>
        <thead>
          <tr>
            {columns.map((c) => <th key={c.key} scope="col" className={clsx(styles.head, c.numeric && styles.num)}>{c.label}</th>)}
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r.key} className={clsx(r.dim && styles.dim, r.open && styles.open)}>
              {r.cells.map((cell, i) => <td key={columns[i]?.key ?? i} className={clsx(columns[i]?.numeric && styles.num)}>{cell}</td>)}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
