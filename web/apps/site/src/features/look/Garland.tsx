import { useEffect, useState } from 'react';
import { BULB_COLORS, garlandShape } from './festive';
import styles from './Garland.module.css';

/** Гирлянда под верхним краем экрана: провод и мерцающие лампочки. Декор, пересчитывается при изменении ширины окна (с задержкой 150 мс). */
export function Garland() {
  const [width, setWidth] = useState(() => window.innerWidth);
  useEffect(() => {
    let timer = 0;
    const onResize = () => { window.clearTimeout(timer); timer = window.setTimeout(() => setWidth(window.innerWidth), 150); };
    window.addEventListener('resize', onResize);
    return () => { window.clearTimeout(timer); window.removeEventListener('resize', onResize); };
  }, []);
  const { wire, bulbs } = garlandShape(width);
  return (
    <div className={styles.garland} aria-hidden="true">
      <svg width={width} height="48" viewBox={`0 0 ${width} 48`}>
        <path d={wire} className={styles.wire} />
        {bulbs.map((b) => (
          <g key={b.k} className={styles.bulb} style={{ '--k': b.k } as React.CSSProperties} transform={`translate(${b.x.toFixed(1)} ${b.y.toFixed(1)})`}>
            <rect x="-2" y="-1" width="4" height="5" rx="1" fill="#3b3552" />
            <path d="M0 3.5c-5 0-6 8-3.4 11.2.9 1 5.9 1 6.8 0C6 11.5 5 3.5 0 3.5z" fill={BULB_COLORS[b.k % BULB_COLORS.length]} />
          </g>
        ))}
      </svg>
    </div>
  );
}
