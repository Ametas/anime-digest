import { type CSSProperties, type ReactNode, useState } from 'react';
import styles from './StackedDays.module.css';

export interface StackedDay {
  key: string;
  /** Короткая подпись под осью; показываются не все, а сколько поместится. */
  label: string;
  /** Полная подпись дня для строки над графиком. */
  title: string;
  /** Величины в порядке `series`. */
  values: readonly number[];
}

export interface StackedDaysProps {
  days: readonly StackedDay[];
  /** Из чего складывается столбик, снизу вверх. Не больше двух: цвета подобраны и проверены для пары. */
  series: readonly [ReactNode] | readonly [ReactNode, ReactNode];
  /** Как печатать число. */
  format?: (value: number) => ReactNode;
  /** Что показывает график целиком: столбики для скринридера украшение, рядом нужна таблица с теми же числами. */
  'aria-label': string;
}

const TICKS = 5;

/** Ряд по дням из одной-двух частей: до трёх месяцев на экране. Чисел над столбиками нет, их показывает строка сверху для дня под указателем, а без него для последнего. */
export function StackedDays({ days, series, format = String, ...rest }: StackedDaysProps) {
  const [hovered, setHovered] = useState<number | null>(null);
  const at = hovered !== null && hovered < days.length ? hovered : days.length - 1;
  const day = days[at];
  const top = Math.max(1, ...days.map((d) => d.values.reduce((sum, v) => sum + v, 0)));
  const step = Math.max(1, Math.ceil(days.length / TICKS));
  return (
    <figure className={styles.chart} role="img" aria-label={rest['aria-label']}>
      <figcaption className={styles.head} aria-hidden="true">
        <b>{day?.title}</b>
        {series.map((name, i) => (
          <span key={i} className={styles.key}><i className={styles[`s${i}`]} />{name} <b>{format(day?.values[i] ?? 0)}</b></span>
        ))}
        <span className={styles.top}>{format(top)}</span>
      </figcaption>
      <div className={styles.plot} aria-hidden="true" onPointerLeave={() => setHovered(null)}>
        {days.map((d, n) => (
          <span key={d.key} className={n === at && hovered !== null ? `${styles.day} ${styles.on}` : styles.day} onPointerEnter={() => setHovered(n)} onPointerDown={() => setHovered(n)}>
            {d.values.map((v, i) => (v > 0 ? <i key={i} className={styles[`s${i}`]} style={{ '--v': v / top } as CSSProperties} /> : null))}
          </span>
        ))}
      </div>
      <div className={styles.axis} aria-hidden="true">
        {days.map((d, n) => <span key={d.key}>{(days.length - 1 - n) % step === 0 && <em>{d.label}</em>}</span>)}
      </div>
    </figure>
  );
}
