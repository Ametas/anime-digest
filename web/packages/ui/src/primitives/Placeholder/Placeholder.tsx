import clsx from 'clsx';
import type { HTMLAttributes, ReactNode } from 'react';
import { Badge } from '../Badge';
import styles from './Placeholder.module.css';

export interface PlaceholderProps extends Omit<HTMLAttributes<HTMLElement>, 'title'> {
  title: ReactNode;
  /** Метка состояния («Скоро»): текст приходит снаружи, `ui` текстов не содержит. */
  label: ReactNode;
  /** Пояснение, что здесь будет. */
  children?: ReactNode;
}

/** Заглушка раздела, которого ещё нет: пунктирная рамка, метка и серые полоски вместо будущего содержимого (полоски декоративны). */
export function Placeholder({ title, label, className, children, ...rest }: PlaceholderProps) {
  return (
    <section className={clsx(styles.placeholder, className)} {...rest}>
      <header className={styles.head}>
        <h3 className={styles.title}>{title}</h3>
        <Badge tone="off">{label}</Badge>
      </header>
      {children && <p className={styles.hint}>{children}</p>}
      <span className={styles.line} aria-hidden="true" />
      <span className={clsx(styles.line, styles.short)} aria-hidden="true" />
    </section>
  );
}
