import { useRef } from 'react';
import { useSheetClosing } from '../Sheet/closing';
import { type DiskRef, useFlight } from './useFlight';
import { usePlay } from './usePlay';
import { type Tone, Wings } from './Wings';
import styles from './Medallion.module.css';

export interface MedallionProps {
  /** Готовый SVG в base64. Для тайного знака сервер присылает только ободок. */
  artwork: string;
  /** Картинка по ссылке (награда с загруженной иконкой): если есть, рисуется она, а `artwork` остаётся запасной (пустая рамка). */
  artworkUrl?: string | null;
  tone: Tone;
  mystery?: boolean;
  dim?: boolean;
  label: string;
  /** Подпись редкости не рисуется, но остаётся для скринридера: для плотных списков, где редкость показана рядом. */
  compact?: boolean;
  diskRef?: DiskRef;
  origin?: DiskRef;
  motion?: 'preview' | 'reveal';
}

/**
 * Знак награды с подписью редкости. Без `motion` — готовая картинка (компактные строки, админка). С `motion` — те же слои порознь: круглое окно, в нём
 * иллюстрация из той же картинки, поверх рамка «Крылья» (`docs/achievement-motion.md`). Полный сценарий только у полученной награды.
 */
export function Medallion({ artwork, artworkUrl, tone, mystery, dim, label, compact, motion, diskRef, origin }: MedallionProps) {
  const returning = useSheetClosing() && origin !== undefined;
  const target = useFlight(origin, returning);
  const root = useRef<HTMLSpanElement>(null);
  usePlay(root, motion, returning);
  const img = <img src={artworkUrl || `data:image/svg+xml;base64,${artwork}`} alt="" loading={origin ? 'eager' : 'lazy'} width={160} height={160} />;
  return (
    <span ref={root} className={styles.root} data-tone={tone} data-motion={motion} data-dim={dim || undefined} data-quiet={dim || mystery || undefined}
      data-flight={origin ? '' : undefined} data-compact={compact || undefined}>
      <span className={styles.label}>{label}</span>
      <span ref={diskRef ?? target} className={styles.disk} aria-hidden="true">
        {motion ? (
          <>
            {tone === 'legendary' && <span className={styles.halo} data-part="" />}
            <span className={styles.window}><span className={styles.center} data-part="">{mystery ? <span className={styles.mark}>?</span> : img}</span></span>
            <Wings tone={tone} />
          </>
        ) : (
          <>{img}{mystery && <span className={styles.mark}>?</span>}</>
        )}
      </span>
    </span>
  );
}
