import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, Placeholder } from '@anime-hub/ui';
import { type FormEvent, useState } from 'react';
import { UserCard } from './UserCard';

/** Поиск по Telegram id. Списка и поиска по имени у API пока нет — для них заглушка. */
export function UserLookup() {
  const { t } = useTranslation('admin');
  const [text, setText] = useState('');
  const [id, setId] = useState<number | null>(null);
  const parsed = /^\d{1,15}$/.test(text.trim()) ? Number(text.trim()) : null;

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (parsed !== null) setId(parsed);
  };

  return (
    <>
      <form onSubmit={submit} role="search" aria-label={t('users.search.label')}>
        <Field label={t('users.search.label')} inputMode="numeric" placeholder={t('users.search.placeholder')} value={text} onChange={(e) => setText(e.target.value)} />
        <Button type="submit" disabled={parsed === null}>{t('users.search.submit')}</Button>
      </form>
      {id === null ? <Placeholder title={t('users.list.title')} label={t('common.soon')}>{t('users.list.hint')}</Placeholder> : <UserCard telegramId={id} />}
    </>
  );
}
