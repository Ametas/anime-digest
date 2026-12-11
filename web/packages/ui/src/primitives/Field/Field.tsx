import clsx from 'clsx';
import { useId, type InputHTMLAttributes, type TextareaHTMLAttributes } from 'react';
import styles from './Field.module.css';

interface Common {
  label: string;
  /** Скрыть подпись визуально, оставив для скринридера (например, у строки поиска). */
  hideLabel?: boolean;
  error?: string;
}

export type FieldProps =
  | (Common & Omit<InputHTMLAttributes<HTMLInputElement>, 'id'> & { multiline?: false })
  | (Common & Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, 'id'> & { multiline: true });

/** Поле ввода с подписью и ошибкой: строка или (`multiline`) многострочный текст. Единственное место, где в проекте есть `<input>` и `<textarea>`. */
export function Field(props: FieldProps) {
  const { label, hideLabel, error, className, multiline, ...rest } = props;
  const id = useId();
  const errId = `${id}-err`;
  const common = { id, 'aria-invalid': error ? (true as const) : undefined, 'aria-describedby': error ? errId : undefined };
  return (
    <div className={clsx(styles.field, className)}>
      <label htmlFor={id} className={hideLabel ? styles.sr : styles.label}>{label}</label>
      {multiline
        ? <textarea className={clsx(styles.input, styles.multiline)} {...common} {...(rest as TextareaHTMLAttributes<HTMLTextAreaElement>)} />
        : <input className={styles.input} {...common} {...(rest as InputHTMLAttributes<HTMLInputElement>)} />}
      {error && <span id={errId} role="alert" className={styles.error}>{error}</span>}
    </div>
  );
}
