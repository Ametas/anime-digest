import { useEffect, useRef } from 'react';
import { drawTinsel } from './tinsel';
import styles from './LogoDeco.module.css';

interface Props {
  /** Тариф платный: золотая корона (на празднике вместо неё колпак с золотым помпоном). */
  pro: boolean;
  /** Праздничное оформление включено: колпак и мишура. */
  fest: boolean;
}

const SPARKS = [
  { x: 12, y: 6, d: -0.3 },
  { x: 34, y: 12, d: -1.4 },
  { x: 54, y: 5, d: -2 },
];

/** Украшения логотипа: корона Pro, на празднике — колпак и мишура с искрами. Всё декор (`aria-hidden`), появляется с пружинящей анимацией. */
export function LogoDeco({ pro, fest }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => { if (fest && canvas.current) drawTinsel(canvas.current); }, [fest]);
  return (
    <>
      {pro && !fest && (
        <span className={`${styles.deco} ${styles.crown}`} aria-hidden="true">
          <svg viewBox="0 0 30 21">
            <defs><linearGradient id="crG" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stopColor="#ffe08a" /><stop offset="1" stopColor="#f2b84b" /></linearGradient></defs>
            <path d="M2 18L1 5l8 6 6-9 6 9 8-6-1 13z" fill="url(#crG)" stroke="#b9791a" strokeWidth="1" strokeLinejoin="round" />
            <rect x="2" y="15" width="26" height="4" rx="1.5" fill="#e0a032" />
            <circle cx="1" cy="4.5" r="1.9" fill="#ffd66b" /><circle cx="15" cy="2" r="1.9" fill="#ffd66b" /><circle cx="29" cy="4.5" r="1.9" fill="#ffd66b" />
            <circle cx="8" cy="17" r="1.5" fill="#e5484d" /><circle cx="15" cy="17" r="1.5" fill="#4aa3ff" /><circle cx="22" cy="17" r="1.5" fill="#2f9e63" />
          </svg>
        </span>
      )}
      {fest && (
        <>
          <span className={`${styles.deco} ${styles.hat}`} aria-hidden="true">
            <svg viewBox="0 0 46 34">
              <path d="M6 25C6 11 16 3 28 4c8 1 12.5 7 12.5 14.5L40 25z" fill="#e5484d" />
              <path d="M28 4c8 1 12.5 7 12.5 14.5L40 25H22c6-6 8-14 6-21z" fill="#b8303a" opacity=".5" />
              <path d="M9 21c1-6 5-11 11-14" fill="none" stroke="#ff8a8e" strokeWidth="1.6" strokeLinecap="round" opacity=".8" />
              <rect x="2" y="22" width="38" height="9" rx="4.5" fill="#fff" />
              <g fill="#d5deec"><circle cx="8" cy="27" r="1.1" /><circle cx="15" cy="25.5" r="1" /><circle cx="22" cy="28" r="1.1" /><circle cx="29" cy="26" r="1" /><circle cx="35" cy="28" r="1.1" /></g>
              <g fill={pro ? '#ffd66b' : '#fff'}><circle cx="40" cy="18.5" r="4.6" /><circle cx="43" cy="16.5" r="2.3" /><circle cx="37.5" cy="21.5" r="2.3" /><circle cx="42.5" cy="21" r="2" /></g>
              <circle cx="38.6" cy="16.8" r="1.2" fill="#fff" opacity=".7" />
            </svg>
          </span>
          <span className={`${styles.deco} ${styles.tin}`} aria-hidden="true">
            <canvas ref={canvas} />
            {SPARKS.map((s) => <i key={s.x} data-ambient className={styles.spark} style={{ '--x': `${s.x}px`, '--y': `${s.y}px`, '--d': `${s.d}s` } as React.CSSProperties} />)}
          </span>
        </>
      )}
    </>
  );
}
