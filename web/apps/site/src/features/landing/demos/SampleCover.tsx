import { Cover } from '@anime-hub/ui';
import styles from '../Demos.module.css';

/** Маленькая нарисованная обложка тайтла из примера: палитра зависит от названия, чтобы один тайтл везде выглядел одинаково. */
export function SampleCover({ name }: { name: string }) {
  let seed = 0;
  for (const ch of name) seed = (seed * 31 + ch.charCodeAt(0)) % 9973;
  return <Cover glyph={name.charAt(0)} seed={seed} className={styles.thumb} />;
}
