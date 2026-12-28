import { useTranslation } from '@anime-hub/i18n';
import { Cover } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { glyphOf } from './model';
import styles from './TitleSheet.module.css';

export interface TitlePreviewProps {
  /** Число для палитры нарисованной обложки: у одного тайтла она всегда одна. */
  seed: number;
  name: string;
  original?: string | null;
  poster?: string | null;
  /** Тип · год · серии одной строкой. */
  meta: string;
  genres?: readonly string[];
  description?: string | null;
  /** Чей это текст описания, если источник его назвал. */
  credit?: string | null;
  /** Действия под описанием (кнопки). */
  children?: ReactNode;
  /** Что положить под обложку (в широкой шторке — левая колонка), например «Открыть страницу». */
  below?: ReactNode;
}

/** Карточка тайтла вне дневника: обложка с названием, строка с типом и годом, жанры, описание и действия. Одна для карточки каталога и для карточки источника. */
export function TitlePreview({ seed, name, original, poster, meta, genres = [], description, credit, children, below }: TitlePreviewProps) {
  const { t } = useTranslation('site');
  const orig = original && original !== name ? original : null;
  return (
    <div className={styles.sheet}>
      <div className={styles.aside}>
        <div className={styles.hero}>
          <Cover fill className={styles.heroCover} src={poster} seed={seed} glyph={glyphOf(name)} meta={meta} />
          <div className={styles.heroBot} aria-hidden="true">
            <span className={styles.heroTitle}>{name}</span>
            {orig && <span className={styles.heroOrig}>{orig}</span>}
          </div>
        </div>
        {below}
      </div>
      <p className={styles.pc}>{meta}</p>
      {genres.length > 0 && <p className={styles.src}>{genres.join(' · ')}</p>}
      {description && <p className={styles.desc}>{description}</p>}
      {description && credit && <p className={styles.src}>{t('titlePage.credit', { name: credit })}</p>}
      {children}
    </div>
  );
}
