import { Slot } from '@radix-ui/react-slot';
import type { ButtonHTMLAttributes } from 'react';
import styles from './OverlayButton.module.css';

export interface OverlayButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  /** Что делает нажатие (название тайтла): кнопка без текста, имя обязательно. */
  'aria-label': string;
  /** Растянуть вместо кнопки переданный дочерний элемент — ссылку роутера на страницу (по ссылке ходят и поисковики). */
  asChild?: boolean;
}

/** Невидимая кнопка (или ссылка, `asChild`) поверх всего родителя: карточка целиком открывает шторку или страницу. Родитель — `position: relative`; поверх неё можно класть свои кнопки с большим `z-index`. */
export function OverlayButton({ className, asChild, ...rest }: OverlayButtonProps) {
  const cls = className ? `${styles.overlay} ${className}` : styles.overlay;
  if (asChild) return <Slot className={cls} data-stretch="" {...rest} />;
  return <button type="button" className={cls} data-stretch="" {...rest} />;
}
