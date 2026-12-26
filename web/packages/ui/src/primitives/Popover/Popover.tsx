import * as Radix from '@radix-ui/react-popover';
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
  children: ReactNode;
}

/** Небольшая панель с действиями у своей кнопки («⋯»): фокус, Esc и закрытие нажатием мимо даёт Radix. Для выбора из списка есть `Select`, для форм — `Sheet`. */
export function Popover({ trigger, label, open, onOpenChange, children }: PopoverProps) {
  return (
    <Radix.Root open={open} onOpenChange={onOpenChange}>
      <Radix.Trigger asChild>{trigger}</Radix.Trigger>
      <PopoverPanel align="end" aria-label={label} className={styles.menu}>{children}</PopoverPanel>
    </Radix.Root>
  );
}
