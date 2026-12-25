import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { type CSSProperties, useState } from 'react';
import { Link } from 'react-router';
import { useFriends, useSendShare } from './hooks';
import styles from './TitleFriends.module.css';

function errorKey(error: unknown): string {
  if (error instanceof ApiError && error.status === 429) return 'friends.share.limit';
  if (error instanceof ApiError && error.status === 409) return 'friends.share.unavailable';
  return 'friends.error';
}

/** «Посоветовать другу»: список друзей загружается по нажатию; кому отправили, видно прямо на кнопке. Отказ получателя отправителю не показываем (так решил API). */
export function ShareTitle({ titleId, style }: { titleId: number; style?: CSSProperties }) {
  const { t } = useTranslation('site');
  const [open, setOpen] = useState(false);
  return (
    <section style={style}>
      <Button size="sm" aria-expanded={open} onClick={() => setOpen(!open)}>{t('friends.share.open')}</Button>
      {open && <Recipients key={titleId} titleId={titleId} />}
    </section>
  );
}

function Recipients({ titleId }: { titleId: number }) {
  const { t } = useTranslation('site');
  const friends = useFriends();
  const send = useSendShare(titleId);
  const [sent, setSent] = useState<ReadonlySet<number>>(new Set());
  if (friends.isPending) return <p className={styles.note} role="status">{t('friends.loading')}</p>;
  if (friends.isError) return <p className={styles.note} role="alert">{t('friends.error')}</p>;
  if (friends.data.items.length === 0) return <p className={styles.note}>{t('friends.share.nobody')} <Button asChild variant="link"><Link to="/friends">{t('friends.share.invite')}</Link></Button></p>;
  return (
    <>
      <ul className={styles.recipients} aria-label={t('friends.share.to')}>
        {friends.data.items.map((f) => (
          <li key={f.link_id}>
            <span className={styles.name}>{f.name}</span>
            <Button size="sm" disabled={sent.has(f.link_id)} loading={send.isPending && send.variables === f.link_id} aria-label={t(sent.has(f.link_id) ? 'friends.share.sentTo' : 'friends.share.sendTo', { name: f.name })}
              onClick={() => send.mutate(f.link_id, { onSuccess: () => setSent((prev) => new Set(prev).add(f.link_id)) })}>{t(sent.has(f.link_id) ? 'friends.share.sent' : 'friends.share.send')}</Button>
          </li>
        ))}
      </ul>
      {send.isError && <p className={styles.note} role="alert">{t(errorKey(send.error))}</p>}
    </>
  );
}
