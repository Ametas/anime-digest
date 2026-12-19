import type { CSSProperties } from 'react';
import { eyesOf } from './eyeGlow';
import { MascotEyes } from './MascotEyes';
import { type MascotChoice, pickMascot } from './mascots';
import styles from './MascotLayer.module.css';
import { useAccent } from './useAccent';

interface Props {
  choice: MascotChoice;
  /** Свечение глаз: часть фоновых эффектов — выключены эффекты, остаётся только контур. */
  glow: boolean;
  /** Глаза в цвет акцента темы вместо собственного цвета маскота. */
  themeEyes: boolean;
  now?: Date;
}

/**
 * Фоновый маскот: контур из общей библиотеки как CSS-маска на слое цвета акцента (перекрашивается с темой и сезоном) и, если для маскота
 * есть разметка, светящиеся глаза поверх (`MascotEyes`) — в одной рамке 2:3, поэтому маска и глаза совпадают при любом размере.
 * Чистый декор: скрыт от скринридера, не ловит клики и фокус, без цикла кадров. Не загрузился файл — маска пустая, рамка тоже ничего не рисует.
 * Ключ по маскоту: при смене выбора слой появляется заново (плавно, если система не просит меньше движения).
 */
export function MascotLayer({ choice, glow, themeEyes, now = new Date() }: Props) {
  const accent = useAccent();
  const mascot = pickMascot(choice, now);
  if (!mascot) return null;
  const marks = glow ? eyesOf(mascot.id) : null;
  return (
    <div key={mascot.id} className={styles.frame} data-mascot={mascot.id} aria-hidden="true">
      <div className={styles.contour} style={{ '--mascot': `url("${mascot.url}")` } as CSSProperties} />
      {marks && <MascotEyes marks={marks} color={themeEyes && accent ? accent : marks.color} />}
    </div>
  );
}
