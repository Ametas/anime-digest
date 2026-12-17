import { Search, X } from 'lucide-react';
import { type InputHTMLAttributes, useEffect, useId, useRef, useState } from 'react';
import { useTyper } from '../../hooks/useTyper';
import { useRise } from '../../hooks/useRise';
import styles from './SearchField.module.css';

export interface SearchFieldProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'id' | 'type' | 'value' | 'onChange'> {
  value: string;
  onValueChange: (value: string) => void;
  /** Подпись поля для скринридера (видимой подписи нет). */
  label: string;
  /** Подпись кнопки «очистить»: тексты приходят снаружи (i18n). */
  clearLabel: string;
  /** Примеры, которые «печатаются» в пустом поле вместо подсказки (пока поле не в фокусе); подсказка-плейсхолдер остаётся для скринридера. */
  typer?: readonly string[];
  /** Клавиша-подсказка справа; нажатие её вне полей ввода переводит фокус сюда. */
  shortcut?: string;
  /** Компактная строка для списков внутри панелей (по умолчанию — крупная, как на экране поиска). */
  compact?: boolean;
  /** Поставить курсор в поле при появлении (экран, который открывают ради поиска). Вместо `autoFocus`: фокус ставится после монтирования, без прокрутки. */
  focusOnMount?: boolean;
}

/** Крупная строка поиска: значок, рамка акцентом, «×» при введённом тексте, подсказка клавиши (`/`) и она же — быстрый переход в поле. */
export function SearchField({ value, onValueChange, label, clearLabel, shortcut, typer, compact, focusOnMount, className, ...rest }: SearchFieldProps) {
  const rise = useRise();
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
  const [focused, setFocused] = useState(false);
  const typed = useTyper(typer ?? [], Boolean(typer) && !focused && value === '');
  useEffect(() => {
    if (focusOnMount) input.current?.focus({ preventScroll: true });
    // только при появлении поля
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  useEffect(() => {
    if (!shortcut) return;
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const typing = target?.matches('input, textarea, select, [contenteditable]') ?? false;
      if (e.key === shortcut && !typing && !e.metaKey && !e.ctrlKey && !e.altKey) { e.preventDefault(); input.current?.focus(); }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [shortcut]);
  return (
    <div {...rise} className={[styles.field, compact && styles.compact, className].filter(Boolean).join(' ')}>
      <Search aria-hidden="true" size={24} className={styles.icon} />
      <label htmlFor={id} className={styles.label}>{label}</label>
      {typer && value === '' && <span className={styles.typer} aria-hidden="true">{typed}<i className={styles.caret} /></span>}
      <input ref={input} id={id} type="search" autoComplete="off" className={typer ? `${styles.input} ${styles.hasTyper}` : styles.input} value={value} onChange={(e) => onValueChange(e.target.value)} onFocus={() => setFocused(true)} onBlur={() => setFocused(false)} {...rest} />
      {value ? (
        <button type="button" className={styles.clear} aria-label={clearLabel} onClick={() => { onValueChange(''); input.current?.focus(); }}><X aria-hidden="true" size={20} /></button>
      ) : shortcut && <kbd className={styles.kbd} aria-hidden="true">{shortcut}</kbd>}
    </div>
  );
}
