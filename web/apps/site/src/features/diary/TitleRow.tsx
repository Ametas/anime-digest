import { Button } from '@anime-hub/ui';
import type { ComponentProps, ReactNode } from 'react';
import { sheetIntent } from './loadContent';
import { TitleCover } from './TitleCover';
import styles from './TitleRow.module.css';
import { useOpenTitle } from './useOpenTitle';

interface Props {
  title: ComponentProps<typeof TitleCover>['title'];
  meta?: string | null;
  /** Кнопка или метка справа. */
  action?: ReactNode;
}

/** Список строк `TitleRow`: выровнен по краю карточки. */
export function TitleList({ className, children }: { className?: string; children: ReactNode }) {
  return <ul className={className ? `${styles.list} ${className}` : styles.list}>{children}</ul>;
}

/** Короткая строка тайтла внутри карточки или шторки: миниатюра, название, пояснение и действие. Нажатие на строку открывает тайтл. */
export function TitleRow({ title, meta, action }: Props) {
  const { openTitle } = useOpenTitle();
  return (
    <li data-row className={styles.row}>
      <TitleCover className={styles.cover} title={title} bare compact />
      <div className={styles.text}>
        <Button variant="row" className={styles.name} title={title.name} {...sheetIntent} onClick={() => openTitle(title.id)}>{title.name}</Button>
        {meta && <p className={styles.meta} title={meta}>{meta}</p>}
      </div>
      {action && <div className={styles.action}>{action}</div>}
    </li>
  );
}
