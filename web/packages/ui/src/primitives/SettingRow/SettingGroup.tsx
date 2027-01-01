import clsx from 'clsx';
import type { ReactNode } from 'react';
import { GroupedProvider } from './grouped';
import styles from './SettingGroup.module.css';

export interface SettingGroupProps {
  title?: ReactNode;
  /** Пояснение под карточкой: общее для всей группы. */
  note?: ReactNode;
  /** Не получилось сохранить: под карточкой, скринридер читает сразу. */
  error?: ReactNode;
  /** `warn`: карточка-предупреждение в рамке цвета внимания. */
  tone?: 'warn';
  /** Без карточки: образцы тем, пилюли и плитки, у которых рамки свои. */
  bare?: boolean;
  /** Группа сейчас ни на что не влияет (выключен главный переключатель): бледная и не нажимается. */
  disabled?: boolean;
  children: ReactNode;
}

/** Группа строк настроек: мелкий заголовок, карточка со строками `SettingRow` и общее пояснение. */
export function SettingGroup({ title, note, error, tone, bare, disabled, children }: SettingGroupProps) {
  return (
    <section className={clsx(styles.group, disabled && styles.off)} inert={disabled}>
      {title && <h3 className={styles.title}>{title}</h3>}
      {bare ? children : <div className={clsx(styles.card, tone && styles[tone])}><GroupedProvider value>{children}</GroupedProvider></div>}
      {error && <p role="alert" className={clsx(styles.note, styles.error)}>{error}</p>}
      {note && <p className={styles.note}>{note}</p>}
    </section>
  );
}
