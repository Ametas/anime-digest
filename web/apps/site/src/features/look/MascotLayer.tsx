import { type CSSProperties, useEffect, useState } from 'react';
import { eyesOf } from './eyeGlow';
import { MascotEyes } from './MascotEyes';
import { type MascotChoice, nextChange, pickMascot, pickPose, type PoseChoice } from './mascots';
import styles from './MascotLayer.module.css';
import { useAccent } from './useAccent';

interface Props {
  choice: MascotChoice;
  pose: PoseChoice;
  /** Свечение глаз: часть фоновых эффектов — выключены эффекты, остаётся только контур. */
  glow: boolean;
  /** Глаза в цвет акцента темы вместо собственного цвета маскота. */
  themeEyes: boolean;
}

/** Время для выбора маскота и позы: обновляется само, когда им пора смениться, даже если страницу не перезагружали. */
function useMascotTime(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = window.setTimeout(() => setNow(new Date()), Math.max(1000, nextChange(now).getTime() - Date.now()));
    return () => window.clearTimeout(timer);
  }, [now]);
  return now;
}

/**
 * Фоновый маскот: контур из общей библиотеки как CSS-маска на слое цвета акцента (перекрашивается с темой и сезоном) и, если для маскота
 * есть разметка, светящиеся глаза поверх (`MascotEyes`) — в одной рамке 2:3, поэтому маска и глаза совпадают при любом размере.
 * Чистый декор: скрыт от скринридера, не ловит клики и фокус, без цикла кадров. Не загрузился файл — маска пустая, рамка тоже ничего не рисует.
 * Ключ по маскоту и позе: при смене выбора слой появляется заново (плавно, если система не просит меньше движения).
 */
export function MascotLayer({ choice, pose: poseChoice, glow, themeEyes }: Props) {
  const now = useMascotTime();
  const accent = useAccent();
  const mascot = pickMascot(choice, now);
  if (!mascot) return null;
  const pose = pickPose(mascot, choice, poseChoice, now);
  const marks = glow ? eyesOf(mascot.id, pose.id) : null;
  return (
    <div key={`${mascot.id}/${pose.id}`} className={styles.frame} data-mascot={mascot.id} data-pose={pose.id} aria-hidden="true">
      <div className={styles.contour} style={{ '--mascot': `url("${pose.url}")` } as CSSProperties} />
      {marks && <MascotEyes marks={marks} color={themeEyes && accent ? accent : marks.color} />}
    </div>
  );
}
