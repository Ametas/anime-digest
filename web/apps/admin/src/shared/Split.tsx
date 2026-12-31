import { useMedia } from '@anime-hub/ui';
import { type ReactNode } from 'react';
import styles from './Split.module.css';

/** Помещаются ли рядом две колонки (меню сайта, меню админки и ещё две). */
export const useWide = () => useMedia('(min-width: 75rem)');

/** Две колонки: на узком экране вторая уходит под первую. `list` — узкая слева (список), `side` — узкая справа (карточка, сводка). */
export function Split({ kind, children }: { kind: 'list' | 'side'; children: ReactNode }) {
  return <div className={`${styles.split} ${styles[kind]}`}>{children}</div>;
}

/** Карточка рядом со списком: новая въезжает при смене `id`, на широком экране держится на виду при прокрутке. */
export function Aside({ id, children }: { id: string; children: ReactNode }) {
  return <div className={styles.aside}><div key={id} className={styles.card}>{children}</div></div>;
}
