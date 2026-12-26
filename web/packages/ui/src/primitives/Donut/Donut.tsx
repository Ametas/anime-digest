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

/** Внешний и внутренний радиусы кольца на холсте 100 × 100. */
const OUT = 47;
const IN = 29;
const point = (r: number, turn: number) => `${(50 + r * Math.cos(turn * 2 * Math.PI)).toFixed(3)} ${(50 + r * Math.sin(turn * 2 * Math.PI)).toFixed(3)}`;
const ring = (r: number) => `M${point(r, 0)}A${r} ${r} 0 1 1 ${point(r, 0.5)}A${r} ${r} 0 1 1 ${point(r, 0)}Z`;

/**
 * Сегмент от `from` до `to` в долях круга — закрашенная фигура, а не штрих (`stroke-dasharray`) по общему кругу: последний штрих кончается ровно там, где круг
 * замыкается, и на видеокарте в этом месте появлялся рваный клин поверх первого сегмента. Полный круг — два кольца, внутреннее вырезано (`evenodd`).
 */
const sector = (from: number, to: number) => {
  if (to - from > 0.999) return ring(OUT) + ring(IN);
  const large = to - from > 0.5 ? 1 : 0;
  return `M${point(OUT, from)}A${OUT} ${OUT} 0 ${large} 1 ${point(OUT, to)}L${point(IN, to)}A${IN} ${IN} 0 ${large} 0 ${point(IN, from)}Z`;
};

/** Кольцевая диаграмма с легендой «цвет · подпись · число». Цвет сегмента — по порядку (`--seg-0..4`), смысл несёт легенда. */
export function Donut({ parts, total, ...rest }: DonutProps) {
  const sum = parts.reduce((s, p) => s + p.value, 0);
  let done = 0;
  return (
    <div className={styles.donut}>
      <div className={styles.chart} role="img" aria-label={rest['aria-label']}>
        <svg viewBox="0 0 100 100" aria-hidden="true">
          {sum > 0 && parts.map((p, i) => {
            const from = done / sum;
            done += p.value;
            return p.value > 0 ? <path key={p.key} className={styles[`seg${i % 5}`]} d={sector(from, done / sum)} /> : null;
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
