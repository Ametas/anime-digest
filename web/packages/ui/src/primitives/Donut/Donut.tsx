import type { ReactNode } from 'react';
import styles from './Donut.module.css';

export interface DonutPart {
  key: string;
  label: ReactNode;
  value: number;
}

export interface DonutProps {
  parts: readonly DonutPart[];
  /** Число в центре (обычно сумма). */
  total: ReactNode;
  'aria-label': string;
}

const R = 38;
const C = 2 * Math.PI * R;

/** Кольцевая диаграмма с легендой «цвет · подпись · число». Цвет сегмента — по порядку (`--seg-0..4`), смысл несёт легенда. */
export function Donut({ parts, total, ...rest }: DonutProps) {
  const sum = parts.reduce((s, p) => s + p.value, 0);
  let offset = 0;
  return (
    <div className={styles.donut}>
      <div className={styles.chart} role="img" aria-label={rest['aria-label']}>
        <svg viewBox="0 0 100 100" aria-hidden="true">
          {sum > 0 && parts.map((p, i) => {
            const len = (p.value / sum) * C;
            const arc = <circle key={p.key} className={styles[`seg${i % 5}`]} cx="50" cy="50" r={R} strokeDasharray={`${len} ${C - len}`} strokeDashoffset={-offset} />;
            offset += len;
            return p.value > 0 ? arc : null;
          })}
        </svg>
        <b className={styles.center}>{total}</b>
      </div>
      <ul className={styles.legend}>
        {parts.map((p, i) => (
          <li key={p.key}><i className={`${styles.dot} ${styles[`seg${i % 5}`]}`} aria-hidden="true" />{p.label} · {p.value}</li>
        ))}
      </ul>
    </div>
  );
}
