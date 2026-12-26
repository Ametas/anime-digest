import type { components } from '@anime-hub/api/site';
import type { CSSProperties } from 'react';
import styles from './MascotFigure.module.css';
import { BASE_POSE, MASCOTS } from './mascots';

type Voice = components['schemas']['Mascot'];

/** Поза, в которой маскот зовёт читать. */
const READING: Record<Voice, string> = { aya: 'shoulder', rei: 'notebook', yuki: 'book', kai: 'point' };

/** Маскот по пояс: контур из общей библиотеки цветом светлого акцента, голова по центру рамки. Чистый декор, скрыт от скринридера. */
export function MascotFigure({ id, className }: { id: Voice; className?: string }) {
  const poses = MASCOTS.find((m) => m.id === id)?.poses ?? [];
  const pose = poses.find((p) => p.id === READING[id]) ?? poses.find((p) => p.id === BASE_POSE);
  if (!pose) return null;
  return (
    <div className={[styles.frame, className].filter(Boolean).join(' ')} data-mascot={id} aria-hidden="true">
      <div className={`${styles.figure} ${styles[id]}`} style={{ '--mascot': `url("${pose.url}")` } as CSSProperties} />
    </div>
  );
}
