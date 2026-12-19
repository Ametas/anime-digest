import clsx from 'clsx';
import { type CSSProperties, useId } from 'react';
import styles from './Bloom.module.css';

export interface BloomProps {
  /** Насколько цветок распустился и повернулся, 0…1 (например, доля прокрутки страницы). */
  progress: number;
  className?: string;
}

const PETALS = 5;
const STAMENS = 14;
/** Лепесток сакуры с выемкой на конце; основание в начале координат. */
const PETAL = 'M0 0 C -34 -22 -40 -78 -14 -104 C -8 -110 -3 -104 0 -96 C 3 -104 8 -110 14 -104 C 40 -78 34 -22 0 0 Z';

/**
 * Цветок сакуры, который раскрывается и поворачивается по `progress`: декоративная картинка без текста и без своей анимации — меняется только
 * вместе с `progress`. Цвет — токен `--sakura`, к концу смешивается с `--accent`. Где и какого размера цветок, решает приложение.
 */
export function Bloom({ progress, className }: BloomProps) {
  const id = useId();
  const p = Math.max(0, Math.min(1, progress));
  const open = Math.min(1, 0.25 + p * 2.2);
  const style = { '--mix': `${Math.round(p * 60)}%` } as CSSProperties;
  return (
    <svg className={clsx(styles.bloom, className)} viewBox="-130 -130 260 260" aria-hidden="true" style={style}>
      <defs>
        <radialGradient id={id} cx=".5" cy="1" r="1">
          <stop offset="0" className={styles.core} />
          <stop offset=".55" className={styles.mid} />
          <stop offset="1" className={styles.edge} />
        </radialGradient>
      </defs>
      <g transform={`rotate(${p * 300})`}>
        {Array.from({ length: PETALS }, (_, i) => (
          <path
            key={i}
            d={PETAL}
            fill={`url(#${id})`}
            className={styles.petal}
            transform={`rotate(${(i * 360) / PETALS}) translate(0 ${-6 * open}) scale(${0.35 + 0.65 * open} ${0.3 + 0.7 * open})`}
          />
        ))}
        <g transform={`scale(${0.4 + 0.6 * open})`}>
          {Array.from({ length: STAMENS }, (_, i) => {
            const a = (i / STAMENS) * Math.PI * 2;
            return (
              <g key={i}>
                <line x1={0} y1={0} x2={Math.cos(a) * 26} y2={Math.sin(a) * 26} className={styles.stamen} />
                <circle cx={Math.cos(a) * 27} cy={Math.sin(a) * 27} r={2.6} className={styles.anther} />
              </g>
            );
          })}
          <circle r={10} className={styles.pistil} />
        </g>
      </g>
    </svg>
  );
}
