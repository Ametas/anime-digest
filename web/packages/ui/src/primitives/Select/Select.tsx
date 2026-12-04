import clsx from 'clsx';
import { useId, type SelectHTMLAttributes } from 'react';
import styles from './Select.module.css';

export interface SelectOption {
  value: string;
  label: string;
}

export interface SelectProps extends Omit<SelectHTMLAttributes<HTMLSelectElement>, 'id' | 'children' | 'onChange'> {
  label: string;
  /** Скрыть подпись визуально, оставив для скринридера. */
  hideLabel?: boolean;
  options: readonly SelectOption[];
  onValueChange: (value: string) => void;
}

/** Выпадающий список на нативном `<select>`: клавиатура, мобильный выбор и доступность даёт браузер. Единственный `<select>` проекта. */
export function Select({ label, hideLabel, options, onValueChange, className, ...rest }: SelectProps) {
  const id = useId();
  return (
    <div className={clsx(styles.field, className)}>
      <label htmlFor={id} className={hideLabel ? styles.sr : styles.label}>{label}</label>
      <select id={id} className={styles.select} onChange={(e) => onValueChange(e.target.value)} {...rest}>
        {options.map((o) => (
          <option key={o.value} value={o.value}>{o.label}</option>
        ))}
      </select>
    </div>
  );
}
