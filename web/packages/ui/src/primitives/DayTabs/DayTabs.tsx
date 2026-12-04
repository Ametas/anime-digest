import * as RadixTabs from '@radix-ui/react-tabs';
import type { ReactNode } from 'react';
import styles from './DayTabs.module.css';

export interface DayTab {
  value: string;
  /** Короткое название дня («пн»). */
  weekday: string;
  /** Число месяца. */
  number: string;
  /** Подпись снизу («2 серии»). */
  note: string;
  /** Сегодняшний день: точка у числа, `aria-current="date"`. */
  today?: boolean;
}

export interface DayTabsProps {
  days: DayTab[];
  value: string;
  onValueChange: (value: string) => void;
  'aria-label': string;
  /** Содержимое выбранного дня. */
  children: ReactNode;
}

/** Неделя карточками-днями (вкладки): день недели, число, подпись. Выбранный день залит акцентом. Содержимое одно, под рядом. */
export function DayTabs({ days, value, onValueChange, children, ...rest }: DayTabsProps) {
  return (
    <RadixTabs.Root value={value} onValueChange={onValueChange}>
      <RadixTabs.List className={styles.week} aria-label={rest['aria-label']}>
        {days.map((d) => (
          <RadixTabs.Trigger key={d.value} value={d.value} className={styles.day} data-rad aria-current={d.today ? 'date' : undefined}>
            <span className={styles.fill} aria-hidden="true" />
            <span className={styles.w}>{d.weekday}</span>{' '}
            <span className={d.today ? `${styles.d} ${styles.today}` : styles.d}>{d.number}</span>{' '}
            <span className={styles.c}>{d.note}</span>
          </RadixTabs.Trigger>
        ))}
      </RadixTabs.List>
      <RadixTabs.Content value={value}>{children}</RadixTabs.Content>
    </RadixTabs.Root>
  );
}
