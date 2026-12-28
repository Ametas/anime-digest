import * as RadixTabs from '@radix-ui/react-tabs';
import { type ReactNode, useRef } from 'react';
import { useSlideIn } from '../../hooks/useSlideIn';
import { Skeleton } from '../Skeleton';
import { TabsPages, type TabsPagesProps } from '../Tabs';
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
  /** Загрузка дня делениями: `filled` из `total`, сверх нормы деления добавляются. Украшение: смысл несут число и подпись. */
  load?: { filled: number; total: number; tone?: 'normal' | 'warn' | 'bad' };
}

export interface DayTabsProps extends Pick<TabsPagesProps, 'onEdge' | 'canEdge' | 'onSwipe' | 'hint'> {
  days: DayTab[];
  value: string;
  onValueChange: (value: string) => void;
  'aria-label': string;
  /** Содержимое выбранного дня. */
  children: ReactNode;
}

/** Неделя карточками-днями (вкладки): день недели, число, подпись. Выбранный день залит акцентом. Содержимое одно, под рядом; дни листаются свайпом по экрану и по тачпаду. */
export function DayTabs({ days, value, onValueChange, onEdge, canEdge, onSwipe, hint, children, ...rest }: DayTabsProps) {
  const week = useRef<HTMLDivElement>(null);
  // неделя сменилась (стрелкой, «Сегодня» или свайпом за край): ряд дней въезжает вместе с содержимым
  useSlideIn(week, days[0]?.value ?? '');
  return (
    <RadixTabs.Root value={value} onValueChange={onValueChange}>
      <div data-slide-track>
        <RadixTabs.List ref={week} className={styles.week} aria-label={rest['aria-label']}>
          {days.map((d) => (
            <RadixTabs.Trigger key={d.value} value={d.value} className={styles.day} data-rad aria-current={d.today ? 'date' : undefined}>
              <span className={styles.fill} aria-hidden="true" />
              <span className={styles.w}>{d.weekday}</span>{' '}
              <span className={d.today ? `${styles.d} ${styles.today}` : styles.d}>{d.number}</span>{' '}
              <span className={styles.c}>{d.note}</span>
              {d.load && (
                <span className={styles.load} data-tone={d.load.tone} aria-hidden="true">
                  {Array.from({ length: Math.max(d.load.total, d.load.filled) }, (_, i) => <i key={i} data-on={i < d.load!.filled || undefined} />)}
                </span>
              )}
            </RadixTabs.Trigger>
          ))}
        </RadixTabs.List>
      </div>
      <TabsPages values={days.map((d) => d.value)} value={value} onValueChange={onValueChange} onEdge={onEdge} canEdge={canEdge} onSwipe={onSwipe} hint={hint}>{children}</TabsPages>
    </RadixTabs.Root>
  );
}

/** Заглушка недели, пока дни ещё не известны: те же семь карточек-дней (сетка и рамки `DayTabs`), внутри — полоски вместо текста. */
export function DayTabsSkeleton() {
  return (
    <div className={styles.week} aria-hidden="true">
      {Array.from({ length: 7 }, (_, i) => (
        <span key={i} className={`${styles.day} ${styles.skDay}`}>
          <Skeleton width="40%" height="10px" />
          <Skeleton width="55%" height="22px" />
          <Skeleton width="70%" height="9px" />
        </span>
      ))}
    </div>
  );
}
