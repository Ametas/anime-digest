import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, Section } from '@anime-hub/ui';
import { TitleCover, useOpenTitle } from '../diary';
import { useAnswerShare, useIncomingShares } from './hooks';
import styles from './Friends.module.css';

/** «Друзья советуют»: рекомендации, которые ждут ответа. Нет рекомендаций — нет и блока. Строка открывает тайтл, справа — взять в дневник или убрать. */
export function IncomingShares() {
  const { t } = useTranslation('site');
  const shares = useIncomingShares();
  const answer = useAnswerShare();
  const { openTitle } = useOpenTitle();
  const items = shares.data;
  if (!items || items.length === 0) return null;
  const busy = (id: number, accept: boolean) => answer.isPending && answer.variables.id === id && answer.variables.accept === accept;
  return (
    <Section title={t('friends.incoming.title')} aside={String(items.length)}>
      <ul className={styles.entries}>
        {items.map((s) => (
          <li key={s.id} className={styles.entry}>
            <TitleCover title={s.title} className={styles.thumb} bare />
            <div className={styles.shareRow}>
              <div className={styles.who}>
                <Button variant="row" className={styles.name} onClick={() => openTitle(s.title.id)}>{s.title.name}</Button>
                <span className={styles.sub}>{t('friends.incoming.from', { name: s.from_name })}</span>
              </div>
              <div className={styles.controls}>
                <Button size="sm" variant="fill" loading={busy(s.id, true)} disabled={answer.isPending} aria-label={t('friends.incoming.acceptOf', { name: s.title.name })} onClick={() => answer.mutate({ id: s.id, accept: true })}>{t('friends.incoming.accept')}</Button>
                <Button size="sm" loading={busy(s.id, false)} disabled={answer.isPending} aria-label={t('friends.incoming.declineOf', { name: s.title.name })} onClick={() => answer.mutate({ id: s.id, accept: false })}>{t('friends.incoming.decline')}</Button>
              </div>
            </div>
          </li>
        ))}
      </ul>
      {answer.isError && <p role="alert" className={styles.error}>{t(answer.error instanceof ApiError && answer.error.status === 429 ? 'friends.incoming.limit' : 'friends.error')}</p>}
    </Section>
  );
}
