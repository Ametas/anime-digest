import * as RadixTabs from '@radix-ui/react-tabs';
import clsx from 'clsx';
import { type ComponentProps, type ReactNode, useCallback, useRef } from 'react';
import { useSlideIn } from '../../hooks/useSlideIn';
import { useSlider } from '../../hooks/useSlider';
import { useSwipe } from '../../hooks/useSwipe';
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

/** Корень вкладок: в нём и ряд, и содержимое. */
const rootOf = (page: HTMLElement | null) => page?.closest<HTMLElement>('[data-orientation]:not([role="tabpanel"])');

export interface TabsPagesProps {
  /** Все вкладки по порядку: по ним листает свайп. */
  values: readonly string[];
  value: string;
  onValueChange: (value: string) => void;
  /** Листнули дальше крайней вкладки (следующая неделя). Нет — за край не листается. */
  onEdge?: (step: 1 | -1) => void;
  /** Есть ли что-то за краем с этой стороны; по умолчанию — да, если есть `onEdge`. Нет — жест не начинается, и содержимое не тянется впустую. */
  canEdge?: (step: 1 | -1) => boolean;
  /** Переключили свайпом, а не нажатием. */
  onSwipe?: () => void;
  /** Подсказка о жесте; видна только на сенсорном экране. */
  hint?: string;
  children: ReactNode;
}

/** Содержимое вкладок, которое листается свайпом вбок: пальцем по экрану или двумя по тачпаду. Одно на все вкладки: меняется вместе с `value`. */
export function TabsPages({ values, value, onValueChange, onEdge, canEdge, onSwipe, hint, children }: TabsPagesProps) {
  const page = useRef<HTMLDivElement>(null);
  useSlideIn(page, value, values);
  const beside = (step: 1 | -1) => values[values.indexOf(value) + step];
  const swipe = useSwipe({
    direction: 'sideways', distance: 64, pull: 0.35,
    // тачпад листает и над самим рядом вкладок
    wheel: (el) => rootOf(el) ?? el,
    can: (step) => beside(step) !== undefined || (onEdge !== undefined && canEdge?.(step) !== false),
    onSwipe: (step) => {
      const next = beside(step);
      if (next === undefined) onEdge?.(step);
      else onValueChange(next);
      onSwipe?.();
      // листали из середины длинного списка: показываем начало новой вкладки и сам ряд, чтобы было видно, где мы
      const list = rootOf(page.current)?.querySelector('[role="tablist"]');
      if (list && list.getBoundingClientRect().top < 0) list.scrollIntoView?.({ block: 'start', behavior: 'instant' });
    },
  });
  const attach = useCallback((el: HTMLDivElement | null) => {
    page.current = el;
    return swipe(el);
  }, [swipe]);
  return (
    <div data-slide-track>
      {hint && <p className={styles.hint} aria-hidden="true">{hint}</p>}
      <RadixTabs.Content ref={attach} value={value} className={styles.page}>{children}</RadixTabs.Content>
    </div>
  );
}
