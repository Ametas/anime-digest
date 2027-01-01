import clsx from 'clsx';
import styles from './Checkbox.module.css';

export interface CheckboxProps {
  label: string;
  /** Скрыть подпись визуально, оставив для скринридера. */
  hideLabel?: boolean;
  checked: boolean;
  /** `range` — нажали с Shift: список может отметить всё от прошлой отметки до этой. */
  onCheckedChange: (checked: boolean, how: { range: boolean }) => void;
  disabled?: boolean;
  className?: string;
}

/** Отметка в списке для выбора нескольких. Нативный флажок в цвете темы; настройки «вкл/выкл» рисует `Switch`. */
export function Checkbox({ label, hideLabel, checked, onCheckedChange, disabled, className }: CheckboxProps) {
  return (
    <label className={clsx(styles.root, className)}>
      <input type="checkbox" className={styles.box} aria-label={hideLabel ? label : undefined} checked={checked} disabled={disabled}
        onChange={(e) => onCheckedChange(e.target.checked, { range: (e.nativeEvent as MouseEvent).shiftKey === true })} />
      {!hideLabel && label}
    </label>
  );
}
