import clsx from 'clsx';
import type { HTMLAttributes, ReactNode } from 'react';
import { useRise } from '../../hooks/useRise';
import styles from './Panel.module.css';

export interface PanelProps extends Omit<HTMLAttributes<HTMLElement>, 'title'> {
  title?: ReactNode;
  /** Пояснение справа от заголовка. */
  aside?: ReactNode;
  /** Заливка: обычная, глубокая (`deep`) или акцентная (`fill`). */
  tone?: 'plain' | 'deep' | 'fill';
  /** Содержимое столбцом с ровными промежутками (таблица, фильтры, форма, кнопка не слипаются). Без него дети идут как есть. */
  flow?: boolean;
  /** Панель открывается целиком (внутри `OverlayButton`): по наведению и фокусу подсвечивается рамка. */
  interactive?: boolean;
}

/** Панель-секция: рамка, заголовок и подпись. Одна панель на весь проект (в демо это `.pn`, `.st`, `.hd2`). */
export function Panel({ title, aside, tone = 'plain', flow, interactive, className, children, ...rest }: PanelProps) {
  const rise = useRise();
  return (
    <section {...rise} data-snow data-glass={tone === 'plain' || undefined} className={clsx(styles.panel, tone !== 'plain' && styles[tone], interactive && styles.interactive, className)} {...rest}>
      {(title || aside) && (
        <header className={styles.head}>
          {title && <h3 className={styles.title}>{title}</h3>}
          {aside && <span className={styles.aside}>{aside}</span>}
        </header>
      )}
      {flow ? <div className={styles.flow}>{children}</div> : children}
    </section>
  );
}
