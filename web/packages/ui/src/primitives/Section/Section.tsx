import type { HTMLAttributes, ReactNode } from 'react';
import { useRise } from '../../hooks/useRise';
import styles from './Section.module.css';

export interface SectionProps extends Omit<HTMLAttributes<HTMLElement>, 'title'> {
  title: ReactNode;
  /** Мелкая подпись справа от заголовка (дата, пояснение). */
  aside?: ReactNode;
}

/** Раздел страницы: линия сверху, заголовок и подпись в одну строку, под ними содержимое. В отличие от `Panel` — без рамки. */
export function Section({ title, aside, className, children, ...rest }: SectionProps) {
  const rise = useRise();
  return (
    <section {...rise} className={className ? `${styles.section} ${className}` : styles.section} {...rest}>
      <header className={styles.head}>
        <h3 className={styles.title}>{title}</h3>
        {aside && <span className={styles.aside}>{aside}</span>}
      </header>
      {children}
    </section>
  );
}
