import * as RadixTabs from '@radix-ui/react-tabs';
import clsx from 'clsx';
import type { ComponentProps } from 'react';
import styles from './Tabs.module.css';

export const Tabs = RadixTabs.Root;

export function TabsList({ className, ...rest }: ComponentProps<typeof RadixTabs.List>) {
  return <RadixTabs.List className={clsx(styles.list, className)} {...rest} />;
}

export interface TabsTriggerProps extends ComponentProps<typeof RadixTabs.Trigger> {
  /** Крупная цифра перед подписью (сколько записей во вкладке); `null` — ещё не загружено, цифры нет. */
  count?: string | null;
}

export function TabsTrigger({ className, count, children, ...rest }: TabsTriggerProps) {
  return (
    <RadixTabs.Trigger className={clsx(styles.trigger, count !== undefined && styles.withCount, className)} {...rest}>
      {count != null && <span className={styles.count}>{count}</span>}
      {count != null && ' '}
      <span>{children}</span>
    </RadixTabs.Trigger>
  );
}

export const TabsContent = RadixTabs.Content;
