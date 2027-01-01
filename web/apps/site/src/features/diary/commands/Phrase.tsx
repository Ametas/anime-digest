import { useTranslation } from '@anime-hub/i18n';
import { Button, Highlight, PencilIcon } from '@anime-hub/ui';
import type { Talk, TalkSnapshot } from './talk';
import styles from './Commands.module.css';

/** Последняя фраза с карандашом и непонятыми кусками: каждый можно исправить или пропустить. */
export function Phrase({ state, talk, rewrite }: { state: TalkSnapshot; talk: Talk; rewrite: () => void }) {
  const { t } = useTranslation('site');
  const { said, unparsed, busy, rewriting } = state;
  const chars = Array.from(said);
  return (
    <>
      <div className={styles.said}>
        <Button size="iconSm" variant="ghost" aria-label={t('commands.rewrite')} disabled={busy != null || rewriting} onClick={rewrite}><PencilIcon /></Button>
        <p className={styles.bubble}><Highlight text={said} ranges={unparsed} /></p>
      </div>
      {unparsed.map((u) => (
        <section key={u.start} className={styles.card} inert={rewriting} data-question={`u${u.start}`} aria-label={t('commands.fragment')}>
          <p className={styles.question}>{t('commands.quote', { text: chars.slice(u.start, u.end).join('') })}</p>
          <p className={styles.meta}>{t(`commands.unparsed.${u.code}`)}</p>
          <div className={styles.actions}>
            <Button size="sm" disabled={busy != null} onClick={() => talk.skip(u)}>{t('commands.skip')}</Button>
            <Button size="sm" variant="ghost" disabled={busy != null} onClick={rewrite}>{t('commands.rewrite')}</Button>
          </div>
        </section>
      ))}
    </>
  );
}
