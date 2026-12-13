import clsx from 'clsx';
import { type ReactNode, useState } from 'react';
import { isSafeExternalUrl } from '../ExternalLink/ExternalLink';
import styles from './Cover.module.css';

const TONES = 6;
const PATTERNS = 5;

export interface CoverProps {
  /** Постер источника. Не загрузился или не разрешён политикой — остаётся нарисованная обложка. */
  src?: string | null;
  /** Крупный знак на нарисованной обложке (первая буква названия). */
  glyph: string;
  /** Число, от которого зависят палитра и узор: у одного тайтла обложка всегда одна и та же. */
  seed: number;
  /** Подпись сверху (тип, год) и название снизу — только на нарисованной обложке. */
  meta?: ReactNode;
  title?: ReactNode;
  /** Растянуть на весь родитель вместо пропорции 2:3 (фон блока «Продолжить»); размер знака и подписей — `--cv-glyph`, `--cv-label` родителя. */
  fill?: boolean;
  className?: string;
}

/** Обложка тайтла 2:3. Постер приходит с адреса источника (хосты разрешает CSP), запасная — рисуется из токенов. Одна на весь проект. */
export function Cover({ src, glyph, seed, meta, title, fill, className }: CoverProps) {
  const [failedSrc, setFailedSrc] = useState<string>();
  const n = Math.abs(seed);
  // Адрес постера — данные внешнего источника: берём только https (как у ExternalLink), иначе рисуем запасную обложку.
  const showPoster = Boolean(src) && isSafeExternalUrl(src ?? '') && src !== failedSrc;
  return (
    <div className={clsx(styles.cover, styles[`tone${n % TONES}`], styles[`pat${Math.floor(n / TONES) % PATTERNS}`], fill && styles.fill, className)}>
      {showPoster ? (
        <img className={styles.poster} src={src ?? undefined} alt="" loading={fill ? 'eager' : 'lazy'} decoding="async" referrerPolicy="no-referrer" onError={() => setFailedSrc(src ?? undefined)} />
      ) : (
        <>
          <span className={styles.meta}>{meta}</span>
          <span className={styles.glyph} aria-hidden="true">{glyph}</span>
          <span className={styles.title}>{title}</span>
        </>
      )}
    </div>
  );
}
