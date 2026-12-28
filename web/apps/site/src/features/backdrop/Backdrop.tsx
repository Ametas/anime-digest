import { Bloom } from '@anime-hub/ui';
import type { CSSProperties } from 'react';
import { Festive, SeasonFx } from '../look';
import { prefersReducedMotion } from '../look/hooks';
import styles from './Backdrop.module.css';
import { useScrollProgress } from './useScrollProgress';

/**
 * Фон гостевых страниц: цветок сакуры плывёт по экрану и распускается вместе с прокруткой, сверху падают лепестки (сезонный слой «весна»,
 * подгружается отдельно). Живёт в каркасе (`GuestLayout`), поэтому при переходах не пропадает и не начинается заново. `reading` — ещё и полоса
 * прогресса чтения у верхнего края. Всё декоративное и скрыто от скринридера. Лепестки не идут при «уменьшить
 * движение»; цветок тогда стоит на месте и меняется только от прокрутки.
 */
export function Backdrop({ reading }: { reading: boolean }) {
  const still = prefersReducedMotion();
  const p = useScrollProgress();
  const arc = Math.sin(p * Math.PI);
  const place = { '--bx': (78 - 50 * arc).toFixed(2), '--by': (32 + 38 * p).toFixed(2), '--bs': (0.8 + 0.3 * arc).toFixed(3) } as CSSProperties;
  const light = typeof document !== 'undefined' && document.documentElement.dataset.look === 'light';
  return (
    <>
      {reading && <span className={styles.progress} style={{ '--sp': p.toFixed(4) } as CSSProperties} aria-hidden="true" />}
      <div className={styles.backdrop} aria-hidden="true">
        <div className={styles.bloomAt} style={place}>
          <Bloom progress={p} className={styles.bloom} />
        </div>
        {!still && (
          <Festive>
            <SeasonFx season="spring" light={light} on />
          </Festive>
        )}
      </div>
    </>
  );
}
