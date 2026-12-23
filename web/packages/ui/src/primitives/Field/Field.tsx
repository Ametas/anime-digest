import clsx from 'clsx';
import { useId, useLayoutEffect, useRef, type InputHTMLAttributes, type TextareaHTMLAttributes } from 'react';
import styles from './Field.module.css';

interface Common {
  label: string;
  /** Скрыть подпись визуально, оставив для скринридера (например, у строки поиска). */
  hideLabel?: boolean;
  error?: string;
  /** Без своей рамки: рамку рисует общий блок вокруг поля и кнопки (ввод чата). */
  bare?: boolean;
}

export type FieldProps =
  | (Common & Omit<InputHTMLAttributes<HTMLInputElement>, 'id'> & { multiline?: false })
  | (Common & Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, 'id'> & { multiline: true; /** Высота идёт за текстом (до предела из стилей), ручного ресайза нет: поле ввода чата. */ autoGrow?: boolean });

/** Поле ввода с подписью и ошибкой: строка или (`multiline`) многострочный текст. Единственное место, где в проекте есть `<input>` и `<textarea>`. */
export function Field(props: FieldProps) {
  // `autoGrow` есть только у многострочного варианта; из пропсов разметки его убираем
  const { label, hideLabel, error, className, bare, multiline, autoGrow = false, ...rest } = props as FieldProps & { autoGrow?: boolean };
  const area = useRef<HTMLTextAreaElement>(null);
  const value = (rest as { value?: unknown }).value;
  // высота по содержимому: сначала сбрасываем, потом берём прокручиваемую высоту; предел задаёт max-height в стилях
  useLayoutEffect(() => {
    const el = area.current;
    if (!autoGrow || !el) return;
    el.style.height = 'auto';
    el.style.height = `${el.scrollHeight + el.offsetHeight - el.clientHeight}px`;
    // полоса прокрутки — только когда текст упёрся в предел: дробная высота строки иначе показывала бы её и в пустом поле
    el.style.overflowY = el.scrollHeight > el.clientHeight + 2 ? 'auto' : 'hidden';
  }, [autoGrow, value]);
  const id = useId();
  const errId = `${id}-err`;
  const common = { id, 'aria-invalid': error ? (true as const) : undefined, 'aria-describedby': error ? errId : undefined };
  return (
    <div data-field={hideLabel ? undefined : ''} className={clsx(styles.field, className)}>
      <label htmlFor={id} className={hideLabel ? styles.sr : styles.label}>{label}</label>
      {multiline
        ? <textarea ref={area} className={clsx(styles.input, styles.multiline, autoGrow && styles.grow, bare && styles.bare)} rows={autoGrow ? 1 : undefined} {...common} {...(rest as TextareaHTMLAttributes<HTMLTextAreaElement>)} />
        : <input className={clsx(styles.input, bare && styles.bare)} {...common} {...(rest as InputHTMLAttributes<HTMLInputElement>)} />}
      {error && <span id={errId} role="alert" className={styles.error}>{error}</span>}
    </div>
  );
}
