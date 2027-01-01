import { Button, Cover } from '@anime-hub/ui';
import { glyphOf } from '../model';
import styles from './Commands.module.css';

/** Вариант тайтла: выбирается нажатием на всю строку. */
export function OptionRow({ name, meta, image, seed, disabled, choose }: { name: string; meta: string; image?: string | null; seed: number; disabled: boolean; choose: () => void }) {
  return (
    <li data-row className={styles.option}>
      <Cover className={styles.thumb} src={image} seed={seed} glyph={glyphOf(name)} />
      <div className={styles.text}>
        <Button variant="row" className={styles.choice} disabled={disabled} onClick={choose}>{name}</Button>
        {meta && <p className={styles.meta}>{meta}</p>}
      </div>
    </li>
  );
}
