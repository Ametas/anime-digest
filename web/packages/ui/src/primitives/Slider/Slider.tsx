import clsx from 'clsx';
import { useId, type InputHTMLAttributes } from 'react';
import styles from './Slider.module.css';

export interface SliderProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'type' | 'id' | 'value' | 'onChange' | 'defaultValue'> {
  /** Подпись: показывается над полосой, скринридер читает её как имя регулятора. */
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  /** Текущее значение подписью справа от названия (например, «2,5×»); без него значение не показывается. */
  valueLabel?: string;
  onValueChange: (value: number) => void;
}

/** Ползунок: нативный `input type=range` (клавиатура, фокус и скринридер работают сами). Единственное место, где он есть в проекте. */
export function Slider({ label, value, min, max, step = 1, valueLabel, onValueChange, className, ...rest }: SliderProps) {
  const id = useId();
  return (
    <div className={clsx(styles.slider, className)}>
      <div className={styles.head}>
        <label htmlFor={id} className={styles.label}>{label}</label>
        {valueLabel && <output htmlFor={id} className={styles.value}>{valueLabel}</output>}
      </div>
      <input
        id={id}
        type="range"
        className={styles.range}
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onValueChange(Number(e.currentTarget.value))}
        {...rest}
      />
    </div>
  );
}
