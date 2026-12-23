import { reducedMotion } from '@anime-hub/ui';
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

/** Сколько растворяется прежняя фигура: вместе с анимацией `out` в стилях. */
const LEAVE_MS = 500;

/** Что сейчас на фоне. */
interface Figure {
  key: string;
  mascot: string;
  pose: string;
  url: string;
}

/** Одна фигура: контур и, если есть разметка, глаза в той же рамке 2:3, поэтому они совпадают при любом размере. */
function Frame({ figure, glow, themeEyes }: { figure: Figure } & Pick<Props, 'glow' | 'themeEyes'>) {
  const accent = useAccent();
  const marks = glow ? eyesOf(figure.mascot, figure.pose) : null;
  return (
    <>
      <div className={styles.contour} style={{ '--mascot': `url("${figure.url}")` } as CSSProperties} />
      {marks && <MascotEyes marks={marks} color={themeEyes && accent ? accent : marks.color} />}
    </>
  );
}

/**
 * Фоновый маскот: контур из общей библиотеки как CSS-маска на слое цвета акцента (перекрашивается с темой и сезоном) и светящиеся глаза поверх (`MascotEyes`).
 * Чистый декор: скрыт от скринридера, не ловит клики и фокус, без цикла кадров. Не загрузился файл — маска пустая, рамка тоже ничего не рисует.
 * Сменились маскот или поза — прежняя фигура растворяется, пока проступает новая; при «уменьшить движение» просто заменяется.
 */
export function MascotLayer({ choice, pose: poseChoice, glow, themeEyes }: Props) {
  const now = useMascotTime();
  const mascot = pickMascot(choice, now);
  const pose = mascot && pickPose(mascot, choice, poseChoice, now);
  const figure: Figure | null = mascot && pose && { key: `${mascot.id}/${pose.id}`, mascot: mascot.id, pose: pose.id, url: pose.url };
  const [current, setCurrent] = useState(figure);
  const [leaving, setLeaving] = useState<Figure | null>(null);
  if (figure?.key !== current?.key) {
    setCurrent(figure);
    setLeaving(reducedMotion() ? null : current);
  }
  useEffect(() => {
    if (!leaving) return;
    const timer = window.setTimeout(() => setLeaving(null), LEAVE_MS);
    return () => window.clearTimeout(timer);
  }, [leaving]);
  return (
    <>
      {figure && (
        <div key={figure.key} className={styles.frame} data-mascot={figure.mascot} data-pose={figure.pose} aria-hidden="true">
          <Frame figure={figure} glow={glow} themeEyes={themeEyes} />
        </div>
      )}
      {leaving && leaving.key !== figure?.key && (
        <div key={leaving.key} className={`${styles.frame} ${styles.leaving}`} aria-hidden="true">
          <Frame figure={leaving} glow={glow} themeEyes={themeEyes} />
        </div>
      )}
    </>
  );
}
