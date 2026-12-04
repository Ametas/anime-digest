import type { ButtonHTMLAttributes } from 'react';
import styles from './OverlayButton.module.css';

export interface OverlayButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  /** Что делает нажатие (название тайтла): кнопка без текста, имя обязательно. */
  'aria-label': string;
}

/** Невидимая кнопка поверх всего родителя (обложка-карточка целиком открывает шторку). Родитель — `position: relative`; поверх неё можно класть свои кнопки с большим `z-index`. */
export function OverlayButton({ className, ...rest }: OverlayButtonProps) {
  return <button type="button" className={className ? `${styles.overlay} ${className}` : styles.overlay} {...rest} />;
}
