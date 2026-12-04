import clsx from 'clsx';
import { useId, type InputHTMLAttributes } from 'react';
import styles from './Field.module.css';

export interface FieldProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'id'> {
  label: string;
  /** Скрыть подпись визуально, оставив для скринридера (например, у строки поиска). */
  hideLabel?: boolean;
  error?: string;
}

/** Поле ввода с подписью и ошибкой. Единственное место, где в проекте есть `<input>` для текста. */
export function Field({ label, hideLabel, error, className, ...rest }: FieldProps) {
  const id = useId();
  const errId = `${id}-err`;
  return (
    <div className={clsx(styles.field, className)}>
      <label htmlFor={id} className={hideLabel ? styles.sr : styles.label}>{label}</label>
      <input id={id} className={styles.input} aria-invalid={error ? true : undefined} aria-describedby={error ? errId : undefined} {...rest} />
      {error && <span id={errId} role="alert" className={styles.error}>{error}</span>}
    </div>
  );
}
