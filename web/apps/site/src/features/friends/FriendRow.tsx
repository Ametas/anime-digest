import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Select, useRise } from '@anime-hub/ui';
import type { components } from '@anime-hub/api/site';
import { useState } from 'react';
import { Link } from 'react-router';
import { useBlockFriend, usePutPrefs, useRemoveFriend, type PrefLevel, LEVELS } from './hooks';
import styles from './Friends.module.css';

type Friend = components['schemas']['FriendItem'];

/** Строка друга: имя открывает его дневник целиком; справа — что вы ему показываете (личная настройка или «как у всех»), убрать и заблокировать с подтверждением. */
export function FriendRow({ friend }: { friend: Friend }) {
  const { t } = useTranslation('site');
  const rise = useRise();
  const prefs = usePutPrefs(friend.link_id);
  const remove = useRemoveFriend();
  const block = useBlockFriend();
  const [confirm, setConfirm] = useState<'remove' | 'block' | null>(null);
  const options = [
    { value: 'inherit', label: t('friends.row.inherit', { level: t(`friends.level.${friend.i_show}`).toLowerCase() }) },
    ...LEVELS.map((l) => ({ value: l, label: t(`friends.level.${l}`) })),
  ];
  const value: PrefLevel = friend.i_show_custom ? friend.i_show : 'inherit';
  const busy = remove.isPending || block.isPending;
  return (
    <li {...rise} className={styles.friend}>
      <div className={styles.who}>
        <Button asChild variant="row" className={styles.name}><Link to={`/friends/${friend.link_id}`}>{friend.name}</Link></Button>
        <span className={styles.sub}>
          <Badge tone={friend.they_show === 'none' ? 'off' : 'lav'}>{t('friends.row.theyShow', { level: t(`friends.level.${friend.they_show}`).toLowerCase() })}</Badge>
        </span>
      </div>
      <div className={styles.controls}>
        <Select label={t('friends.row.iShow', { name: friend.name })} hideLabel value={value} options={options} disabled={prefs.isPending} onValueChange={(v) => prefs.mutate({ level: v as PrefLevel })} />
        {confirm ? (
          <span className={styles.confirm} role="group" aria-label={t(`friends.confirm.${confirm}`, { name: friend.name })}>
            <span>{t(`friends.confirm.${confirm}`, { name: friend.name })}</span>
            <Button size="sm" variant="danger" loading={busy} onClick={() => (confirm === 'remove' ? remove : block).mutate(friend.link_id)}>{t('friends.confirm.yes')}</Button>
            <Button size="sm" disabled={busy} onClick={() => setConfirm(null)}>{t('friends.confirm.no')}</Button>
          </span>
        ) : (
          <span className={styles.actions}>
            <Button size="sm" variant="linkDanger" onClick={() => setConfirm('remove')}>{t('friends.row.remove')}</Button>
            <Button size="sm" variant="linkDanger" onClick={() => setConfirm('block')}>{t('friends.row.block')}</Button>
          </span>
        )}
      </div>
      {(prefs.isError || remove.isError || block.isError) && <p role="alert" className={styles.error}>{t('friends.error')}</p>}
    </li>
  );
}
