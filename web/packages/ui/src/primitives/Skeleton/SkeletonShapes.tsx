import clsx from 'clsx';
import type { HTMLAttributes } from 'react';
import { Skeleton } from './Skeleton';
import styles from './SkeletonShapes.module.css';

/** Ширина «строки текста» в заглушке: разная от строки к строке, чтобы не было забора; одна и та же при каждой отрисовке. */
const width = (i: number, base: number, spread: number) => `${base + ((i * 17) % spread)}%`;

interface Labelled {
  /** Подпись для скринридера: заглушка становится статусом «загружаем». Без неё — просто декор внутри уже озвученного блока. */
  'aria-label'?: string;
  className?: string;
}

const status = (label?: string) => (label ? { role: 'status' as const, 'aria-label': label } : {});

/**
 * Заглушка списка строк: миниатюра слева (обложка 2:3 или круглый аватар), две строки текста и короткий хвост справа (время, оценка, кнопка).
 * Форма та же, что у строк дневника, расписания, друзей и поиска.
 */
export function SkeletonList({ rows = 5, thumb = 'cover', trailing = false, className, ...rest }: Labelled & { rows?: number; thumb?: 'cover' | 'round' | 'none'; trailing?: boolean }) {
  return (
    <ul className={clsx(styles.list, className)} {...status(rest['aria-label'])}>
      {Array.from({ length: rows }, (_, i) => (
        <li key={i} className={clsx(styles.row, thumb === 'none' && styles.noThumb)}>
          {thumb === 'cover' && <Skeleton shape="cover" width="44px" />}
          {thumb === 'round' && <Skeleton width="40px" height="40px" className={styles.round} />}
          <span className={styles.text}>
            <Skeleton width={width(i, 46, 38)} height="14px" />
            <Skeleton width={width(i, 26, 24)} height="10px" />
          </span>
          {trailing && <Skeleton width="3.5rem" height="18px" />}
        </li>
      ))}
    </ul>
  );
}

/** Заглушка карточки обложкой: обложка 2:3, название и строка мета — как у карточек каталога и дневника. Сетку задаёт вызывающий. */
export function SkeletonCard({ className }: { className?: string }) {
  return (
    <span className={clsx(styles.card, className)}>
      <Skeleton shape="cover" />
      <Skeleton width="82%" height="13px" />
      <Skeleton width="48%" height="10px" />
    </span>
  );
}

/** Ряд или сетка карточек обложками. `rail` — карточки фиксированной ширины в строку (ленты страницы тайтла); иначе резиновая сетка. */
export function SkeletonCards({ count = 6, rail = false, className, ...rest }: Labelled & { count?: number; rail?: boolean }) {
  return (
    <div className={clsx(rail ? styles.rail : styles.grid, className)} {...status(rest['aria-label'])}>
      {Array.from({ length: count }, (_, i) => <SkeletonCard key={i} />)}
    </div>
  );
}

/** Заглушка абзаца: несколько строк, последняя короче. */
export function SkeletonText({ lines = 4, className, ...rest }: Labelled & { lines?: number }) {
  return (
    <div className={clsx(styles.text, styles.paragraph, className)} {...status(rest['aria-label'])}>
      {Array.from({ length: lines }, (_, i) => <Skeleton key={i} width={i === lines - 1 ? '58%' : width(i, 88, 12)} height="12px" />)}
    </div>
  );
}

/** Заглушка строк настроек: слева название и подсказка, справа место под переключатель или кнопку — как `SettingRow`. */
export function SkeletonSettings({ rows = 4, className, ...rest }: Labelled & { rows?: number }) {
  return (
    <div className={clsx(styles.settings, className)} {...status(rest['aria-label'])}>
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className={styles.setting}>
          <span className={styles.text}>
            <Skeleton width={width(i, 30, 22)} height="14px" />
            <Skeleton width={width(i, 50, 30)} height="10px" />
          </span>
          <Skeleton width="6.5rem" height="32px" className={styles.pill} />
        </div>
      ))}
    </div>
  );
}

/**
 * Составная заглушка экрана: обычный блок, который для скринридера — статус «загружаем» (`aria-label`), пока внутри заглушки в раскладке
 * настоящего экрана. Раскладку задаёт `className` экрана — так заглушка совпадает с будущим содержимым.
 */
export function SkeletonGroup({ 'aria-label': label, children, ...rest }: HTMLAttributes<HTMLDivElement> & { 'aria-label': string }) {
  return (
    <div role="status" aria-label={label} aria-busy="true" {...rest}>
      {children}
    </div>
  );
}
