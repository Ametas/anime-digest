import * as RadixTabs from '@radix-ui/react-tabs';
import clsx from 'clsx';
import { type ComponentProps, useRef } from 'react';
import { useSlider } from '../../hooks/useSlider';
import styles from './Tabs.module.css';

export const Tabs = RadixTabs.Root;

export interface TabsListProps extends ComponentProps<typeof RadixTabs.List> {
  /** Без нижней линии и отступа: ряд вкладок стоит в строке с другими элементами (у строки своя линия). */
  bare?: boolean;
}

export function TabsList({ bare, className, children, ...rest }: TabsListProps) {
  const ref = useRef<HTMLDivElement>(null);
  useSlider(ref, "[data-state='active']", null);
  return (
    <RadixTabs.List ref={ref} className={clsx(styles.list, bare && styles.bare, className)} {...rest}>
      {children}
      <span className={styles.indicator} aria-hidden="true" />
    </RadixTabs.List>
  );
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
