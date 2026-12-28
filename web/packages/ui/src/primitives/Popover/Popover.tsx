import * as Radix from '@radix-ui/react-popover';
import clsx from 'clsx';
import type { ReactNode } from 'react';
import styles from './Popover.module.css';
import { PopoverPanel } from './PopoverPanel';

export interface PopoverProps {
  /** Кнопка (`Button`), которая открывает панель. */
  trigger: ReactNode;
  /** Имя панели для скринридера. */
  label: string;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  /** `menu` — узкий столбик действий под правым краем кнопки; `wide` — широкая панель выбора под левым. */
  size?: 'menu' | 'wide';
  /** Кнопки внизу: стоят на месте, пока содержимое прокручивается. */
  footer?: ReactNode;
  children: ReactNode;
}

/** Небольшая панель с действиями у своей кнопки («⋯»): фокус, Esc и закрытие нажатием мимо даёт Radix. Для выбора из списка есть `Select`, для больших форм — `Sheet`. */
export function Popover({ trigger, label, open, onOpenChange, size = 'menu', footer, children }: PopoverProps) {
  return (
    <Radix.Root open={open} onOpenChange={onOpenChange}>
      <Radix.Trigger asChild>{trigger}</Radix.Trigger>
      <PopoverPanel align={size === 'menu' ? 'end' : 'start'} aria-label={label} className={clsx(styles.box, styles[size])}>
        <div className={styles.body}>{children}</div>
        {footer && <div className={styles.footer}>{footer}</div>}
      </PopoverPanel>
    </Radix.Root>
  );
}
