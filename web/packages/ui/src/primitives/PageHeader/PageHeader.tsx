import type { HTMLAttributes, ReactNode } from 'react';
import { useRise } from '../../hooks/useRise';
import styles from './PageHeader.module.css';

export interface PageHeaderProps extends Omit<HTMLAttributes<HTMLElement>, 'title'> {
  title: ReactNode;
  /** Короткая подпись справа от заголовка (дата, пояснение). */
  caption?: ReactNode;
}

/** Шапка экрана: огромный заголовок с акцентной точкой и подпись справа. Точка декоративна и в имя заголовка не входит. */
export function PageHeader({ title, caption, className, ...rest }: PageHeaderProps) {
  const rise = useRise();
  return (
    <header {...rise} className={className ? `${styles.top} ${className}` : styles.top} {...rest}>
      <h1 className={styles.title}>{title}<i aria-hidden="true">.</i></h1>
      {caption && <p className={styles.caption}>{caption}</p>}
    </header>
  );
}
