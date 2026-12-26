import { useTranslation } from '@anime-hub/i18n';
import { Button, ChoiceCards, Field, SettingRow, Sheet, SkeletonSettings, Switch } from '@anime-hub/ui';
import { type FormEvent, useState } from 'react';
import { BlockedList } from './BlockedList';
import { type Level, LEVELS, useFriendSettings, usePutFriendSettings } from './hooks';
import styles from './Friends.module.css';

/** Имя для друзей: пустое — имя из хаба. Сохраняется кнопкой, а не на каждую букву. */
function AliasForm({ alias, accept }: { alias: string | null | undefined; accept: boolean }) {
  const { t } = useTranslation('site');
  const save = usePutFriendSettings();
  const [text, setText] = useState(alias ?? '');
  const dirty = text.trim() !== (alias ?? '');
  const submit = (e: FormEvent) => { e.preventDefault(); save.mutate({ alias: text.trim(), accept_shares: accept }); };
  return (
    <form className={styles.aliasForm} onSubmit={submit}>
      <Field label={t('friends.me.alias')} value={text} maxLength={32} placeholder={t('friends.me.aliasPlaceholder')} onChange={(e) => setText(e.target.value)} />
      <Button type="submit" size="sm" loading={save.isPending} disabled={!dirty}>{t('friends.me.save')}</Button>
      <p className={styles.hint}>{t('friends.me.aliasHint')}</p>
    </form>
  );
}

function Settings() {
  const { t } = useTranslation('site');
  const settings = useFriendSettings();
  const save = usePutFriendSettings();
  if (settings.isPending) return <SkeletonSettings rows={4} aria-label={t('friends.loading')} />;
  if (settings.isError) return <p role="alert">{t('friends.error')}</p>;
  const s = settings.data;
  return (
    <>
      <ChoiceCards<Level> layout="list" aria-label={t('friends.me.level')} value={s.default_level} disabled={save.isPending}
        options={LEVELS.map((l) => ({ value: l, label: t(`friends.level.${l}`), content: <><b>{t(`friends.level.${l}`)}</b><span className={styles.hint}>{t(`friends.levelHint.${l}`)}</span></> }))}
        onValueChange={(v) => save.mutate({ default_level: v, accept_shares: s.accept_shares })} />
      <AliasForm key={s.alias ?? ''} alias={s.alias} accept={s.accept_shares} />
      <SettingRow title={t('friends.me.accept')} hint={t('friends.me.acceptHint')}>
        <Switch aria-label={t('friends.me.accept')} checked={s.accept_shares} disabled={save.isPending} onCheckedChange={(v) => save.mutate({ accept_shares: v })} />
      </SettingRow>
      {save.isError && <p role="alert" className={styles.error}>{t('friends.error')}</p>}
    </>
  );
}

/** Шторка «Как меня видят»: общий уровень, имя для друзей, приём советов и заблокированные. Личные исключения — в меню на карточке друга. Права по этим настройкам проверяет API. */
export function VisibilitySheet({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const { t } = useTranslation('site');
  return (
    <Sheet size="narrow" open={open} onOpenChange={onOpenChange} title={t('friends.me.title')} description={t('friends.me.hint')} closeLabel={t('friends.close')}>
      <div className={styles.sheet}>
        <Settings />
        <BlockedList />
      </div>
    </Sheet>
  );
}
