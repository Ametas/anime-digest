import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, Section, SettingRow, Select, SkeletonSettings, Switch } from '@anime-hub/ui';
import { type FormEvent, useState } from 'react';
import { type Level, LEVELS, useFriendSettings, usePutFriendSettings } from './hooks';
import styles from './Friends.module.css';

/** Имя для друзей: пустое — имя из хаба. Сохраняется кнопкой, а не на каждую букву. */
function AliasRow({ alias, accept }: { alias: string | null | undefined; accept: boolean }) {
  const { t } = useTranslation('site');
  const save = usePutFriendSettings();
  const [text, setText] = useState(alias ?? '');
  const dirty = text.trim() !== (alias ?? '');
  const submit = (e: FormEvent) => { e.preventDefault(); save.mutate({ alias: text.trim(), accept_shares: accept }); };
  return (
    <SettingRow title={t('friends.me.alias')} hint={t('friends.me.aliasHint')}>
      <form className={styles.aliasForm} onSubmit={submit}>
        <Field label={t('friends.me.alias')} hideLabel value={text} maxLength={32} placeholder={t('friends.me.aliasPlaceholder')} onChange={(e) => setText(e.target.value)} />
        <Button type="submit" size="sm" loading={save.isPending} disabled={!dirty}>{t('friends.me.save')}</Button>
      </form>
    </SettingRow>
  );
}

/** Как меня видят друзья: общий уровень, имя для друзей и приём рекомендаций. Личные исключения — в строке друга. Права по этим настройкам проверяет API. */
export function MyVisibility() {
  const { t } = useTranslation('site');
  const settings = useFriendSettings();
  const save = usePutFriendSettings();
  if (settings.isPending) return <Section title={t('friends.me.title')}><SkeletonSettings rows={3} aria-label={t('friends.loading')} /></Section>;
  if (settings.isError) return <p role="alert">{t('friends.error')}</p>;
  const s = settings.data;
  const options = LEVELS.map((l) => ({ value: l, label: t(`friends.level.${l}`) }));
  return (
    <Section title={t('friends.me.title')}>
      <SettingRow title={t('friends.me.level')} hint={t(`friends.levelHint.${s.default_level}`)}>
        <Select label={t('friends.me.level')} hideLabel value={s.default_level} options={options} disabled={save.isPending}
          onValueChange={(v) => save.mutate({ default_level: v as Level, accept_shares: s.accept_shares })} />
      </SettingRow>
      <AliasRow key={s.alias ?? ''} alias={s.alias} accept={s.accept_shares} />
      <SettingRow title={t('friends.me.accept')} hint={t('friends.me.acceptHint')}>
        <Switch aria-label={t('friends.me.accept')} checked={s.accept_shares} disabled={save.isPending} onCheckedChange={(v) => save.mutate({ accept_shares: v })} />
      </SettingRow>
      {save.isError && <p role="alert" className={styles.error}>{t('friends.error')}</p>}
    </Section>
  );
}
