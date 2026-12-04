import type { ReactNode } from 'react';
import styles from './Ring.module.css';

export interface RingProps {
  /** Доля от 0 до 1. */
  value: number;
  /** Что в центре кольца (число). */
  children: ReactNode;
  /** Читаемое значение для скринридера («9,2 из 10»). */
  'aria-label': string;
}

const R = 45;
const C = 2 * Math.PI * R;

/** Кольцо-метр с числом в центре. Кольцо — украшение, смысл несёт подпись `aria-label` и число. */
export function Ring({ value, children, ...rest }: RingProps) {
  const v = Math.max(0, Math.min(1, value));
  return (
    <div className={styles.ring} role="img" aria-label={rest['aria-label']}>
      <svg viewBox="0 0 100 100" aria-hidden="true">
        <circle className={styles.track} cx="50" cy="50" r={R} />
        <circle className={styles.arc} cx="50" cy="50" r={R} strokeDasharray={`${C * v} ${C}`} style={{ '--c': C } as React.CSSProperties} />
      </svg>
      <b className={styles.center}>{children}</b>
    </div>
  );
}
