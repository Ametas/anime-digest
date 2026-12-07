import type { ReactNode } from 'react';
import styles from './Facts.module.css';

/** Свойства «название — значение» в две колонки (профиль пользователя и подобное); на узкой ширине название над значением. Только админка. */
export function Facts({ items }: { items: readonly { label: string; value: ReactNode }[] }) {
  return (
    <dl className={styles.facts}>
      {items.map((i) => (
        <div key={i.label} className={styles.row}>
          <dt>{i.label}</dt>
          <dd>{i.value}</dd>
        </div>
      ))}
    </dl>
  );
}
