import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import type { CSSProperties } from 'react';
import { eyesOf } from './eyeGlow';
import styles from './MascotSign.module.css';

/** Маскоты с голосом: те, кто пишет посты и реплики. */
type Voice = components['schemas']['Mascot'];

/** Портреты 128 × 128: квадрат вокруг глаз из контура `libs/go/mascots` (весь контур весит в 15 раз больше). Как и контур, это маска. */
const files = import.meta.glob<string>('./faces/*.webp', { eager: true, query: '?url', import: 'default' });
export const faceOf = (id: Voice): string | undefined => files[`./faces/${id}.webp`];

/**
 * Подпись маскота: лицо, имя и роль в редакции. `compact` — под репликой: лицо меньше и без роли; `size="lg"` — крупный портрет, подпись под ним; `size="sm"` — в строке мелкого текста.
 * `advised` — вместо имени «Посоветовала Ая»: чей это совет.
 */
export function MascotSign({ id, compact, size, advised }: { id: Voice; compact?: boolean; size?: 'lg' | 'sm'; advised?: boolean }) {
  const { t } = useTranslation('common');
  const look = { '--voice': eyesOf(id)?.color ?? 'var(--accent)', '--face': `url("${faceOf(id)}")` } as CSSProperties;
  return (
    <span className={[styles.sign, compact && styles.compact, size && styles[size]].filter(Boolean).join(' ')} style={look}>
      <span className={styles.face} aria-hidden="true" />
      <span className={styles.who}>
        <b>{t(`mascots.${id}.${advised ? 'advised' : 'name'}`)}</b>
        {!compact && size !== 'sm' && <small>{t(`mascots.${id}.role`)}</small>}
      </span>
    </span>
  );
}
