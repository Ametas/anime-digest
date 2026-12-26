import * as Radix from '@radix-ui/react-popover';
import clsx from 'clsx';
import type { ComponentProps } from 'react';
import styles from './Popover.module.css';

/** Всплывающая панель у кнопки: вид, место и анимация одни на проект. На ней стоят и `Popover`, и выпадающий список `Select`. */
export function PopoverPanel({ className, ...rest }: ComponentProps<typeof Radix.Content>) {
  return (
    <Radix.Portal>
      <Radix.Content sideOffset={6} collisionPadding={12} className={clsx(styles.panel, className)} {...rest} />
    </Radix.Portal>
  );
}
