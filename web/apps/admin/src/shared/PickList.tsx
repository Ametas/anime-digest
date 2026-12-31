import { Button, LiveList, useSlider } from '@anime-hub/ui';
import { type ReactNode, useRef } from 'react';
import styles from './PickList.module.css';

export interface PickItem {
  key: string;
  title: ReactNode;
  hint?: ReactNode;
  /** Подсказка просит внимания (ждут темы, нет тем). */
  warn?: boolean;
  dim?: boolean;
}

/** Список слева от карточки: отметка перетекает к выбранному пункту, решённый пункт сворачивается. Только админка. */
export function PickList({ label, items, value, onPick }: { label: string; items: readonly PickItem[]; value: string; onPick: (key: string) => void }) {
  const box = useRef<HTMLDivElement>(null);
  useSlider(box, '[data-on]', `${value} ${items.map((i) => i.key).join(' ')}`);
  return (
    <div ref={box} className={styles.box} data-glass>
      <span className={styles.mark} aria-hidden="true" />
      <LiveList className={styles.list} aria-label={label} items={items.map((i) => ({
        key: i.key,
        on: i.key === value,
        node: (
          <div className={i.dim ? `${styles.item} ${styles.dim}` : styles.item}>
            <Button variant="row" aria-current={i.key === value ? 'true' : undefined} onClick={() => onPick(i.key)}>{i.title}</Button>
            {i.hint && <span className={i.warn ? styles.warn : styles.hint}>{i.hint}</span>}
          </div>
        ),
      }))} />
    </div>
  );
}
