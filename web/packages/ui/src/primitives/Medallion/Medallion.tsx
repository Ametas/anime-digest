import { type DiskRef, useFlight } from './useFlight';
import styles from './Medallion.module.css';

export interface MedallionProps {
  /** Готовый SVG в base64. Для тайного знака сервер присылает только ободок. */
  artwork: string;
  /** Картинка по ссылке (награда с загруженной иконкой): если есть, рисуется она, а `artwork` остаётся запасной (пустая рамка). */
  artworkUrl?: string | null;
  tone: 'common' | 'uncommon' | 'rare' | 'epic' | 'legendary' | 'mythic';
  mystery?: boolean;
  dim?: boolean;
  label: string;
  /** Подпись редкости не рисуется, но остаётся для скринридера: для плотных списков, где редкость показана рядом. */
  compact?: boolean;
  diskRef?: DiskRef;
  origin?: DiskRef;
  returning?: boolean;
  motion?: 'preview' | 'reveal';
}

/** Декоративная иллюстрация с подписью. Одинакова для витрины и компактной строки. */
export function Medallion({ artwork, artworkUrl, tone, mystery, dim, label, compact, motion, diskRef, origin, returning }: MedallionProps) {
  const target = useFlight(origin, returning);
  const src = artworkUrl || `data:image/svg+xml;base64,${artwork}`;
  return (
    <span className={styles.root} data-tone={tone} data-motion={motion} data-dim={dim || undefined} data-compact={compact || undefined}>
      <span className={styles.label}>{label}</span>
      <span ref={diskRef ?? target} className={styles.disk} aria-hidden="true">
        <img className={styles.frame} src={src} alt="" loading={origin ? 'eager' : 'lazy'} width={160} height={160} />
        {motion && !mystery && <img className={styles.icon} src={src} alt="" loading={origin ? 'eager' : 'lazy'} width={160} height={160} />}
        {mystery && <span className={styles.mark}>?</span>}
      </span>
    </span>
  );
}
