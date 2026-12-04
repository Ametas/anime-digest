import { Search, X } from 'lucide-react';
import { type InputHTMLAttributes, useEffect, useId, useRef } from 'react';
import { useRise } from '../../hooks/useRise';
import styles from './SearchField.module.css';

export interface SearchFieldProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'id' | 'type' | 'value' | 'onChange'> {
  value: string;
  onValueChange: (value: string) => void;
  /** Подпись поля для скринридера (видимой подписи нет). */
  label: string;
  /** Подпись кнопки «очистить»: тексты приходят снаружи (i18n). */
  clearLabel: string;
  /** Клавиша-подсказка справа; нажатие её вне полей ввода переводит фокус сюда. */
  shortcut?: string;
}

/** Крупная строка поиска: значок, рамка акцентом, «×» при введённом тексте, подсказка клавиши (`/`) и она же — быстрый переход в поле. */
export function SearchField({ value, onValueChange, label, clearLabel, shortcut, className, ...rest }: SearchFieldProps) {
  const rise = useRise();
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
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
    <div {...rise} className={className ? `${styles.field} ${className}` : styles.field}>
      <Search aria-hidden="true" size={24} className={styles.icon} />
      <label htmlFor={id} className={styles.label}>{label}</label>
      <input ref={input} id={id} type="search" autoComplete="off" className={styles.input} value={value} onChange={(e) => onValueChange(e.target.value)} {...rest} />
      {value ? (
        <button type="button" className={styles.clear} aria-label={clearLabel} onClick={() => { onValueChange(''); input.current?.focus(); }}><X aria-hidden="true" size={20} /></button>
      ) : shortcut && <kbd className={styles.kbd} aria-hidden="true">{shortcut}</kbd>}
    </div>
  );
}
