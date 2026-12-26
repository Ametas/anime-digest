import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, ChoiceCards, MoreIcon, Popover } from '@anime-hub/ui';
import { useState } from 'react';
import { LEVELS, type PrefLevel, useBlockFriend, useFriendSettings, usePutPrefs, useRemoveFriend } from './hooks';
import styles from './Friends.module.css';

type Friend = components['schemas']['FriendItem'];

/** «⋯» на карточке друга: что вы ему показываете (лично или «как всем»), что открыто вам, убрать и заблокировать с подтверждением. */
export function FriendMenu({ friend }: { friend: Friend }) {
  const { t } = useTranslation('site');
  const [open, setOpen] = useState(false);
  const [confirm, setConfirm] = useState<'remove' | 'block' | null>(null);
  const common = useFriendSettings().data?.default_level;
  const prefs = usePutPrefs(friend.link_id);
  const remove = useRemoveFriend();
  const block = useBlockFriend();
  const busy = remove.isPending || block.isPending;
  const toggle = (next: boolean) => { setOpen(next); setConfirm(null); };
  const row = (value: PrefLevel, label: string) => ({ value, label, content: label });
  const level = (l: PrefLevel) => t(`friends.level.${l}`);
  return (
    <Popover open={open} onOpenChange={toggle} label={t('friends.row.menu', { name: friend.name })}
      trigger={<Button size="icon" variant="ghost" className={styles.more} aria-label={t('friends.row.menu', { name: friend.name })}><MoreIcon /></Button>}>
      {confirm ? (
        <>
          <p>{t(`friends.confirm.${confirm}`, { name: friend.name })}</p>
          <div className={styles.row}>
            <Button size="sm" variant="danger" loading={busy} onClick={() => (confirm === 'remove' ? remove : block).mutate(friend.link_id)}>{t('friends.confirm.yes')}</Button>
            <Button size="sm" disabled={busy} onClick={() => setConfirm(null)}>{t('friends.confirm.no')}</Button>
          </div>
        </>
      ) : (
        <>
          <p className={styles.hint}>{t('friends.row.iShow', { name: friend.name })}</p>
          <ChoiceCards<PrefLevel> layout="list" aria-label={t('friends.row.iShow', { name: friend.name })} value={friend.i_show_custom ? friend.i_show : 'inherit'} disabled={prefs.isPending}
            options={[row('inherit', common ? t('friends.row.inherit', { level: level(common).toLowerCase() }) : t('friends.row.inheritPlain')), ...LEVELS.map((l) => row(l, level(l)))]}
            onValueChange={(v) => prefs.mutate({ level: v }, { onSuccess: () => toggle(false) })} />
          <p className={styles.hint}>{t('friends.row.theyShow', { level: level(friend.they_show).toLowerCase() })}</p>
          <div className={styles.danger}>
            <Button size="sm" variant="linkDanger" onClick={() => setConfirm('remove')}>{t('friends.row.remove')}</Button>
            <Button size="sm" variant="linkDanger" onClick={() => setConfirm('block')}>{t('friends.row.block')}</Button>
          </div>
        </>
      )}
      {(prefs.isError || remove.isError || block.isError) && <p role="alert" className={styles.error}>{t('friends.error')}</p>}
    </Popover>
  );
}
