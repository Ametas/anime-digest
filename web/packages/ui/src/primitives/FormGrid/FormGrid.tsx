import clsx from 'clsx';
import type { FormHTMLAttributes, ReactNode } from 'react';
import styles from './FormGrid.module.css';

export interface FormGridProps extends FormHTMLAttributes<HTMLFormElement> {
  /** Содержимое под полями на всю ширину сетки: длинное поле, пояснение, ошибка. */
  below?: ReactNode;
  /** Кнопки формы: отдельной строкой под полями, выровнены по левому краю. */
  actions?: ReactNode;
}

/** Форма с полями в адаптивной сетке (рядом, пока хватает ширины, иначе друг под другом) и кнопками отдельной строкой: поля и кнопки не слипаются. */
export function FormGrid({ below, actions, className, children, ...rest }: FormGridProps) {
  return (
    <form className={clsx(styles.grid, className)} {...rest}>
      {children}
      {below && <div className={styles.below}>{below}</div>}
      {actions && <div className={styles.actions}>{actions}</div>}
    </form>
  );
}
