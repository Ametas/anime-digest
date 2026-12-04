import * as RadixSwitch from '@radix-ui/react-switch';
import clsx from 'clsx';
import type { ComponentProps } from 'react';
import styles from './Switch.module.css';

export type SwitchProps = Omit<ComponentProps<typeof RadixSwitch.Root>, 'children'> & {
  /** Доступное имя, если рядом нет `<label>`. */
  'aria-label'?: string;
};

/** Переключатель on/off: поведение и роль `switch` даёт Radix, вид и анимация — наши. */
export function Switch({ className, ...rest }: SwitchProps) {
  return (
    <RadixSwitch.Root className={clsx(styles.root, className)} {...rest}>
      <RadixSwitch.Thumb className={styles.thumb} />
    </RadixSwitch.Root>
  );
}
