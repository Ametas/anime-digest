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

/** Цвет голоса маскота: рамка и подложка того, что он говорит. */
export const voiceOf = (id: Voice): string => eyesOf(id)?.color ?? 'var(--accent)';

/**
 * Подпись маскота: лицо, имя и роль в редакции. `compact` — под репликой: лицо меньше и без роли; `size="lg"` — крупный портрет, подпись под ним; `size="sm"` — в строке мелкого текста.
 * `as` — вместо имени: `advised` — «Посоветовала Ая» (чей это совет), `opinion` — «Мнение Аи» (заголовок его текста).
 */
export function MascotSign({ id, compact, size, as = 'name' }: { id: Voice; compact?: boolean; size?: 'lg' | 'sm'; as?: 'name' | 'advised' | 'opinion' }) {
  const { t } = useTranslation('common');
  const look = { '--voice': voiceOf(id), '--face': `url("${faceOf(id)}")` } as CSSProperties;
  return (
    <span className={[styles.sign, compact && styles.compact, size && styles[size]].filter(Boolean).join(' ')} style={look}>
      <span className={styles.face} aria-hidden="true" />
      <span className={styles.who}>
        <b>{t(`mascots.${id}.${as}`)}</b>
        {!compact && size !== 'sm' && <small>{t(`mascots.${id}.role`)}</small>}
      </span>
    </span>
  );
}
