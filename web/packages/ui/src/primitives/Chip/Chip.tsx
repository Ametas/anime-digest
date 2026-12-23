import type { ButtonHTMLAttributes, ReactNode } from 'react';
import styles from './Chip.module.css';

export interface ChipProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'onChange'> {
  /** Включён ли переключатель (`aria-pressed`). */
  pressed: boolean;
  onPressedChange: (pressed: boolean) => void;
  /** Число справа от подписи (сколько записей под этим чипом). */
  count?: ReactNode;
  /** Приглушить: под чипом ничего нет, но выбрать его можно. */
  dim?: boolean;
  /** `sm`: плотный чип для длинных списков в шторке. */
  size?: 'md' | 'sm';
}

/** Чип-переключатель: пунктирная пилюля, включённая заливается. Для фильтров («Франшиза», источники) и «По франшизам». Нативная кнопка с `aria-pressed`. */
export function Chip({ pressed, onPressedChange, count, dim, size = 'md', className, children, ...rest }: ChipProps) {
  const cls = [styles.chip, dim && styles.dim, size === 'sm' && styles.sm, className].filter(Boolean).join(' ');
  return (
    <button type="button" className={cls} aria-pressed={pressed} data-rad onClick={() => onPressedChange(!pressed)} {...rest}>
      <span className={styles.fill} aria-hidden="true" />
      {children}
      {count != null && <>{' '}<span className={styles.count}>{count}</span></>}
    </button>
  );
}
