import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, OverlayButton, Panel, Section } from '@anime-hub/ui';
import { TitleCover, useOpenTitle, useTitleMeta } from '../diary';
import { useAnswerShare, useIncomingShares } from './hooks';
import { useActiveLabel } from './model';
import board from './FriendsBoard.module.css';
import styles from './Friends.module.css';

/** «Вам советуют»: рекомендации, которые ждут ответа. Нет рекомендаций — нет и блока. Карточка открывает тайтл, кнопки берут его в планы или убирают. */
export function IncomingShares() {
  const { t } = useTranslation('site');
  const shares = useIncomingShares();
  const answer = useAnswerShare();
  const when = useActiveLabel();
  const meta = useTitleMeta();
  const { openTitle } = useOpenTitle();
  const items = shares.data;
  if (!items || items.length === 0) return null;
  const busy = (id: number, accept: boolean) => answer.isPending && answer.variables.id === id && answer.variables.accept === accept;
  return (
    <Section plain title={t('friends.incoming.title')}>
      <ul className={board.cards}>
        {items.map((s) => (
          <li key={s.id}>
            <Panel interactive className={board.share}>
              <OverlayButton aria-label={s.title.name} onClick={() => openTitle(s.title.id)} />
              <TitleCover title={s.title} className={board.shareCover} bare compact />
              <div className={board.shareText}>
                <span className={board.meta}>{t('friends.incoming.from', { name: s.from_name, when: when(s.created_at) })}</span>
                <b className={board.name}>{s.title.name}</b>
                <span className={board.meta}>{meta(s.title)}</span>
                <div className={board.answers}>
                  <Button size="sm" variant="fill" loading={busy(s.id, true)} disabled={answer.isPending} aria-label={t('friends.incoming.acceptOf', { name: s.title.name })} onClick={() => answer.mutate({ id: s.id, accept: true })}>{t('friends.incoming.accept')}</Button>
                  <Button size="sm" variant="ghost" loading={busy(s.id, false)} disabled={answer.isPending} aria-label={t('friends.incoming.declineOf', { name: s.title.name })} onClick={() => answer.mutate({ id: s.id, accept: false })}>{t('friends.incoming.decline')}</Button>
                </div>
              </div>
            </Panel>
          </li>
        ))}
      </ul>
      {answer.isError && <p role="alert" className={styles.error}>{t(answer.error instanceof ApiError && answer.error.status === 429 ? 'friends.incoming.limit' : 'friends.error')}</p>}
    </Section>
  );
}
