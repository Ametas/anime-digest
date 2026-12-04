import type { HTMLAttributes, ReactNode } from 'react';
import { useRise } from '../../hooks/useRise';
import styles from './SettingRow.module.css';

export interface SettingRowProps extends Omit<HTMLAttributes<HTMLElement>, 'title'> {
  title: ReactNode;
  /** Пояснение под названием. */
  hint?: ReactNode;
  /** Что идёт после названия в той же строке (метка тарифа). */
  badge?: ReactNode;
  /** Орган управления справа (переключатель, кнопка, выбор). Доступное имя ему задаёт вызывающий. */
  children?: ReactNode;
}

/** Строка настроек: название и пояснение слева, орган управления справа, линия сверху. Одна на все экраны настроек. */
export function SettingRow({ title, hint, badge, className, children, ...rest }: SettingRowProps) {
  const rise = useRise();
  return (
    <section {...rise} className={className ? `${styles.row} ${className}` : styles.row} {...rest}>
      <div className={styles.text}>
        <h3 className={styles.title}>{title}{badge}</h3>
        {hint && <p className={styles.hint}>{hint}</p>}
      </div>
      {children && <div className={styles.control}>{children}</div>}
    </section>
  );
}
