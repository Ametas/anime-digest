import { Slot } from '@radix-ui/react-slot';
import clsx from 'clsx';
import type { ButtonHTMLAttributes } from 'react';
import styles from './Button.module.css';

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'outline' | 'fill' | 'ghost' | 'danger' | 'light' | 'onFill' | 'link';
  size?: 'md' | 'sm';
  /** Идёт операция: кнопка не нажимается, скринридер слышит «занято». */
  loading?: boolean;
  /** Отрисовать вместо `<button>` переданный дочерний элемент (например, ссылку роутера). */
  asChild?: boolean;
}

/** Единственная кнопка проекта: заливка по ховеру, нажатие, состояния загрузки и недоступности. */
export function Button({ variant = 'outline', size = 'md', loading, asChild, className, disabled, type, ...rest }: ButtonProps) {
  const Comp = asChild ? Slot : 'button';
  return (
    <Comp
      className={clsx(styles.btn, styles[variant], size === 'sm' && styles.sm, className)}
      disabled={asChild ? undefined : disabled || loading}
      aria-busy={loading || undefined}
      aria-disabled={asChild && (disabled || loading) ? true : undefined}
      type={asChild ? undefined : (type ?? 'button')}
      {...rest}
    />
  );
}
