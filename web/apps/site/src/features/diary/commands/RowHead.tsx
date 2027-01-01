import { Cover } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { glyphOf } from '../model';
import type { CommandOption, CommandRow } from './model';
import { useCommandText } from './useCommandText';
import styles from './Commands.module.css';

type Shown = Pick<CommandOption, 'display_name' | 'image_url' | 'season' | 'part' | 'year'> & { title_id?: CommandRow['title_id'] };

/** Обложка, название и сезон с годом: шапка карточки черновика, вопроса и итога. */
export function RowHead({ title, meta, action, small }: { title: Shown; meta?: ReactNode; action?: ReactNode; small?: boolean }) {
  const { place } = useCommandText();
  const line = meta ?? place(title);
  return (
    <div className={styles.head}>
      <Cover className={small ? styles.thumb : styles.cover} src={title.image_url} seed={title.title_id ?? 0} glyph={glyphOf(title.display_name)} />
      <div className={styles.text}>
        <h4 className={styles.name}>{title.display_name}</h4>
        {line && <p className={styles.meta}>{line}</p>}
      </div>
      {action && <div className={styles.corner}>{action}</div>}
    </div>
  );
}
