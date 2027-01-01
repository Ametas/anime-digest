import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, Select, Slider } from '@anime-hub/ui';
import { type FormEvent, useState } from 'react';
import { type Status, STATUSES } from '../model';
import type { CommandEdit, CommandRow, CommandValues } from './model';
import styles from './Commands.module.css';

/** Предел API для номера серии, когда число серий неизвестно. */
const MAX_EPISODE = 9999;
const RATINGS = Array.from({ length: 10 }, (_, i) => 10 - i);

/** Что просили записать, даже если это нарушает правило: от этого значения начинается правка. */
function asked({ after, before, intent }: CommandRow): CommandValues {
  if (after) return after;
  return {
    status: intent.status ?? before?.status ?? 'watching',
    progress: intent.progress ?? (before?.progress ?? 0) + (intent.delta ?? 0),
    rating: intent.rating !== undefined ? intent.rating : before?.rating,
  };
}

/** Поле названия открыли кнопкой: курсор сразу в нём. */
const focusField = (form: HTMLFormElement | null) => form?.querySelector('input')?.focus();

interface Props { row: CommandRow; busy: boolean; edit: (change: CommandEdit) => Promise<boolean>; close: () => void }

/** Правка карточки: серия, статус, оценка и другой тайтл. До «Готово» меняются только числа на экране. */
export function RowEditor({ row, busy, edit, close }: Props) {
  const { t } = useTranslation('site');
  const from = asked(row);
  const max = row.ceiling ?? MAX_EPISODE;
  const [episode, setEpisode] = useState(() => String(Math.min(Math.max(from.progress, 0), max)));
  const [status, setStatus] = useState<Status>(from.status);
  const [rating, setRating] = useState(() => String(from.rating != null && RATINGS.includes(from.rating) ? from.rating : ''));
  const [name, setName] = useState<string>();
  const planned = status === 'planned';
  const progress = /^\d{1,4}$/.test(episode) ? Number(episode) : NaN;
  const valid = planned || progress <= max;
  const step = (by: number) => setEpisode(String(Math.min(Math.max((progress || 0) + by, 0), max)));

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (busy || !valid) return;
    const value = rating ? Number(rating) : null;
    const set = {
      ...(status !== from.status || (planned && row.issue) ? { status } : {}),
      ...(!planned && progress !== from.progress ? { progress } : {}),
      ...(!planned && value !== (from.rating ?? null) ? { rating: value } : {}),
    };
    if (Object.keys(set).length === 0 || await edit({ id: row.id, set })) close();
  }
  async function rename(e: FormEvent) {
    e.preventDefault();
    if (name?.trim() && await edit({ id: row.id, query: name.trim() })) close();
  }
  if (name != null) {
    return (
      <form ref={focusField} className={styles.form} onSubmit={(e) => void rename(e)}>
        <Field label={t('commands.edit.name')} value={name} maxLength={100} autoComplete="off" onChange={(e) => setName(e.target.value)} />
        <div className={styles.actions}>
          <Button size="sm" type="submit" variant="fill" loading={busy} disabled={!name.trim()}>{t('commands.edit.find')}</Button>
          <Button size="sm" variant="ghost" onClick={() => setName(undefined)}>{t('commands.edit.back')}</Button>
        </div>
      </form>
    );
  }
  return (
    <form className={styles.form} onSubmit={(e) => void submit(e)}>
      {!planned && (
        <>
          <div className={styles.counter}>
            <Button radial size="icon" aria-label={t('commands.edit.minus')} disabled={!(progress > 0)} onClick={() => step(-1)}>−</Button>
            <Field label={t('commands.edit.episode')} hideLabel inputMode="numeric" autoComplete="off" value={episode} onChange={(e) => setEpisode(e.target.value.trim())}
              error={valid ? undefined : t('commands.edit.range', { max })} />
            <Button radial size="icon" aria-label={t('commands.edit.plus')} disabled={progress >= max} onClick={() => step(1)}>+</Button>
          </div>
          {row.ceiling != null && row.ceiling > 0 && (
            <Slider label={t('commands.edit.slider')} min={0} max={row.ceiling} value={Math.min(progress || 0, row.ceiling)} aria-valuetext={t('commands.edit.of', { value: progress || 0, max })}
              valueLabel={t('commands.edit.of', { value: progress || 0, max })} onValueChange={(v) => setEpisode(String(v))} />
          )}
        </>
      )}
      <div className={styles.pair}>
        <Select label={t('commands.edit.status')} value={status} options={STATUSES.map((s) => ({ value: s, label: t(`diary.status.${s}`) }))} onValueChange={(v) => setStatus(v as Status)} />
        {!planned && <Select label={t('commands.edit.rating')} value={rating} options={[{ value: '', label: t('commands.edit.noRating') }, ...RATINGS.map((r) => ({ value: String(r), label: String(r) }))]} onValueChange={setRating} />}
      </div>
      <div className={styles.actions}>
        <Button size="sm" type="submit" variant="fill" loading={busy} disabled={!valid}>{t('commands.edit.done')}</Button>
        <Button size="sm" variant="ghost" onClick={close}>{t('commands.edit.cancel')}</Button>
        <Button size="sm" variant="link" onClick={() => setName(row.display_name)}>{t('commands.edit.other')}</Button>
      </div>
    </form>
  );
}
