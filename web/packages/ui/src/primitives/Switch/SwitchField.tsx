import clsx from 'clsx';
import { useId, type ReactNode } from 'react';
import { Switch, type SwitchProps } from './Switch';
import styles from './SwitchField.module.css';

export interface SwitchFieldProps extends Omit<SwitchProps, 'id' | 'aria-label' | 'aria-describedby'> {
  label: ReactNode;
  /** Пояснение под подписью; читается скринридером вместе с переключателем. */
  hint?: ReactNode;
}

/** Переключатель с подписью (и пояснением): подпись кликабельна и даёт доступное имя. Одна на весь проект. */
export function SwitchField({ label, hint, className, ...rest }: SwitchFieldProps) {
  const id = useId();
  const hintId = `${id}-hint`;
  return (
    <div className={clsx(styles.field, className)}>
      <Switch id={id} aria-describedby={hint ? hintId : undefined} {...rest} />
      <div className={styles.text}>
        <label htmlFor={id}>{label}</label>
        {hint && <span id={hintId} className={styles.hint}>{hint}</span>}
      </div>
    </div>
  );
}
