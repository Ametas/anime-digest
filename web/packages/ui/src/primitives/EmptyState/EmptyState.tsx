import type { HTMLAttributes, ReactNode } from 'react';
import { useRise } from '../../hooks/useRise';
import styles from './EmptyState.module.css';

export interface EmptyStateProps extends Omit<HTMLAttributes<HTMLDivElement>, 'title'> {
  title: ReactNode;
  /** Действие под текстом (кнопка или ссылка). */
  action?: ReactNode;
  /** Рисунок рядом с текстом: показывает, что здесь появится. Скринридер его пропускает. */
  art?: ReactNode;
}

/** Пустое место экрана: пунктирная рамка, крупное слово и пояснение. Одно на весь проект (дневник, расписание, поиск). */
export function EmptyState({ title, action, art, className, children, ...rest }: EmptyStateProps) {
  const rise = useRise();
  const text = <><b>{title}</b>{children}{action && <div className={styles.action}>{action}</div>}</>;
  return (
    <div {...rise} data-glass className={className ? `${styles.empty} ${className}` : styles.empty} {...rest}>
      {art ? <div className={styles.beside}><div>{text}</div><div aria-hidden="true">{art}</div></div> : text}
    </div>
  );
}
