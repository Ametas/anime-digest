import type { HTMLAttributes, ReactNode } from 'react';
import { useRise } from '../../hooks/useRise';
import styles from './Section.module.css';

export interface SectionHeadProps {
  title: ReactNode;
  /** Мелкая подпись справа от заголовка (дата, пояснение, переход). */
  aside?: ReactNode;
  /** Без линии сверху и крупнее: раздел внутри вкладки или колонки, где линия уже есть. */
  plain?: boolean;
}

/** Строка заголовка раздела. Отдельно от `Section` нужна там, где рядом стоят чужие кнопки (`heading` у `Carousel`). */
export function SectionHead({ title, aside, plain }: SectionHeadProps) {
  return (
    <header className={plain ? `${styles.head} ${styles.plain}` : styles.head}>
      <h3 className={styles.title}>{title}</h3>
      {aside && <span className={styles.aside}>{aside}</span>}
    </header>
  );
}

export interface SectionProps extends Omit<HTMLAttributes<HTMLElement>, 'title'>, SectionHeadProps {}

/** Раздел страницы: линия сверху, заголовок и подпись в одну строку, под ними содержимое. В отличие от `Panel` — без рамки. */
export function Section({ title, aside, plain, className, children, ...rest }: SectionProps) {
  const rise = useRise();
  return (
    <section {...rise} className={className ? `${styles.section} ${className}` : styles.section} {...rest}>
      <SectionHead title={title} aside={aside} plain={plain} />
      {children}
    </section>
  );
}
