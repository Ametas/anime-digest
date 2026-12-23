import type { HTMLAttributes, ReactNode } from 'react';
import { useRise } from '../../hooks/useRise';
import styles from './EmptyState.module.css';

export interface EmptyStateProps extends Omit<HTMLAttributes<HTMLDivElement>, 'title'> {
  title: ReactNode;
  /** Действие под текстом (кнопка или ссылка). */
  action?: ReactNode;
}

/** Пустое место экрана: пунктирная рамка, крупное слово и пояснение. Одно на весь проект (дневник, расписание, поиск). */
export function EmptyState({ title, action, className, children, ...rest }: EmptyStateProps) {
  const rise = useRise();
  return (
    <div {...rise} data-glass className={className ? `${styles.empty} ${className}` : styles.empty} {...rest}>
      <b>{title}</b>
      {children}
      {action && <div className={styles.action}>{action}</div>}
    </div>
  );
}
