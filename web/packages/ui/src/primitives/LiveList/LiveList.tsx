import { type HTMLAttributes, memo, type ReactNode, type Ref, useState } from 'react';
import { Reveal } from '../Reveal';
import styles from './LiveList.module.css';

export interface LiveItem {
  key: string;
  node: ReactNode;
  /** Пункт выбран: по `data-on` его находит скользящий индикатор (`useSlider`). */
  on?: boolean;
}

export interface LiveListProps extends Omit<HTMLAttributes<HTMLUListElement>, 'children'> {
  items: readonly LiveItem[];
  ref?: Ref<HTMLUListElement>;
}

/** Уходящий пункт показывает то, что в нём было: данных о нём снаружи уже нет. */
const Kept = memo(function Kept({ children }: { here: boolean; children: ReactNode }) { return children; }, (_, next) => !next.here);

/** Порядок на экране: новые ключи по списку, а ушедшие остаются после своего прежнего соседа, пока сворачиваются. */
export function mergeOrder(shown: readonly string[], now: readonly string[]): string[] {
  const next = [...now];
  shown.forEach((key, i) => {
    if (next.includes(key)) return;
    next.splice(i === 0 ? 0 : next.indexOf(shown[i - 1]!) + 1, 0, key);
  });
  return next;
}

/**
 * Живой список: решённое дело сворачивается на глазах, новое выезжает на своём месте, соседи не прыгают. Первые пункты появляются вместе с экраном.
 * Для очередей, где пункт исчезает после действия (что разобрать, темы, карантин). Линию между пунктами рисует сам список.
 */
export function LiveList({ items, className, ...rest }: LiveListProps) {
  const now = items.map((i) => i.key);
  const [first] = useState(() => new Set(now));
  const [shown, setShown] = useState(now);
  const order = mergeOrder(shown, now);
  // производное состояние: ушедшие пункты помним прямо в рендере, без эффекта и лишнего кадра
  if (order.length !== shown.length || order.some((key, i) => key !== shown[i])) setShown(order);
  const byKey = new Map(items.map((i) => [i.key, i]));
  return (
    <ul className={className ? `${styles.list} ${className}` : styles.list} {...rest}>
      {order.map((key) => {
        const item = byKey.get(key);
        return (
          <li key={key} className={styles.item} data-on={item?.on || undefined} inert={!item}>
            <Reveal open={item !== undefined} still={first.has(key)} onExited={() => setShown((s) => s.filter((k) => k !== key))}>
              <Kept here={item !== undefined}>{item?.node}</Kept>
            </Reveal>
          </li>
        );
      })}
    </ul>
  );
}
