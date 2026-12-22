import type { components } from '@anime-hub/api/admin';
import { useTranslation } from '@anime-hub/i18n';
import styles from './Memory.module.css';

/** Реакция другого маскота: цитата и имя, как под постом в канале. */
export function Quote({ reaction }: { reaction: components['schemas']['Reaction'] }) {
  const { t } = useTranslation('admin');
  return (
    <figure className={styles.quote}>
      <blockquote>{reaction.text}</blockquote>
      <figcaption>— {t(`editorial.memory.names.${reaction.author}`)}</figcaption>
    </figure>
  );
}
