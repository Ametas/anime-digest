import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, ExternalLink, Field } from '@anime-hub/ui';
import { type CSSProperties, type FormEvent, useState } from 'react';
import { type Media, wordsFor } from '../media';
import { VibixPlayer } from './VibixPlayer';
import { useWatchLinkOf, usePutWatchLink, useRemoveWatchLink, useWatchLink } from './hooks';
import styles from './TitleSheet.module.css';

/** Что сказать человеку об отказе API: «не похоже на ссылку» (400), «сайт не прошёл проверку» (409), остальное — общая ошибка. */
function errorKey(error: unknown): string {
  if (error instanceof ApiError && error.status === 400) return 'diary.link.bad';
  if (error instanceof ApiError && error.status === 409) return 'diary.link.rejected';
  return 'diary.link.error';
}

/**
 * Ссылка «где смотрю» (у манги «где читаю») у записи (как в боте): «Смотреть» открывает сайт в новой вкладке, «Изменить» и «Удалить» правят её.
 * Сохраняется сразу; сайт, которого ещё не видели, проверяют модераторы, но ссылка уже работает. Адрес проверяет API.
 */
export function WatchLinkSection({ titleId, name, media, style }: { titleId: number; name: string; media: Media; style?: CSSProperties }) {
  const { t } = useTranslation('site');
  const player = useWatchLinkOf(titleId).data?.player;
  const link = useWatchLink(titleId);
  const put = usePutWatchLink(titleId);
  const remove = useRemoveWatchLink(titleId);
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState('');
  // сбой загрузки ссылки не должен ломать шторку: без данных раздела просто нет
  if (!player && (link.isPending || link.isError)) return null;
  const current = link.data;
  const open = (value: string) => { put.reset(); setText(value); setEditing(true); };
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (text.trim()) put.mutate(text.trim(), { onSuccess: () => setEditing(false) });
  };
  return (
    <section style={style}>
      <h4>{t('diary.link.title', { context: wordsFor(media) })}</h4>
      <div className={styles.linkActs}>
        {player && <VibixPlayer key={titleId} player={player} name={name} />}
        {!current && !editing && link.isSuccess && <Button size="sm" onClick={() => open('')}>{t('diary.link.add')}</Button>}
      </div>
      {link.isPending || link.isError ? null : editing ? (
        <form className={styles.linkForm} onSubmit={submit}>
          <Field label={t('diary.link.label')} placeholder="https://" value={text} onChange={(e) => setText(e.target.value)} maxLength={500} error={put.isError ? t(errorKey(put.error)) : undefined} />
          <p className={styles.pc}>{t('diary.link.hint')}</p>
          <div className={styles.linkActs}>
            <Button type="submit" variant="fill" size="sm" loading={put.isPending} disabled={!text.trim()}>{t('diary.link.save')}</Button>
            <Button size="sm" onClick={() => setEditing(false)}>{t('diary.link.cancel')}</Button>
          </div>
        </form>
      ) : current ? (
        <div className={styles.linkView}>
          <Button asChild variant="fill" size="sm"><ExternalLink href={current.url}>{t('diary.link.watch', { host: current.host, context: wordsFor(media) })}</ExternalLink></Button>
          <Button size="sm" onClick={() => open(current.url)}>{t('diary.link.change')}</Button>
          <Button size="sm" variant="linkDanger" loading={remove.isPending} onClick={() => remove.mutate()}>{t('diary.link.remove')}</Button>
          <p className={styles.pc}>{t(current.status === 'approved' ? 'diary.link.approved' : 'diary.link.pending')}</p>
        </div>
      ) : null}
    </section>
  );
}
