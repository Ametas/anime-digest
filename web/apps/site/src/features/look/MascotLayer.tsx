import type { CSSProperties } from 'react';
import { type MascotChoice, pickMascot } from './mascots';
import styles from './MascotLayer.module.css';

/**
 * Фоновый маскот: контур из общей библиотеки как CSS-маска на слое цвета акцента, поэтому он сам перекрашивается со сменой темы и сезона.
 * Чистый декор: скрыт от скринридера, не ловит клики и фокус, без цикла кадров. Не загрузился файл — маска пустая, на фоне ничего нет.
 * Ключ по маскоту: при смене выбора слой появляется заново (плавно, если система не просит меньше движения).
 */
export function MascotLayer({ choice, now = new Date() }: { choice: MascotChoice; now?: Date }) {
  const mascot = pickMascot(choice, now);
  if (!mascot) return null;
  return <div key={mascot.id} className={styles.layer} data-mascot={mascot.id} aria-hidden="true" style={{ '--mascot': `url("${mascot.url}")` } as CSSProperties} />;
}
