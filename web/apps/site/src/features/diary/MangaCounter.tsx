import { useTranslation } from '@anime-hub/i18n';
import { Button, Field } from '@anime-hub/ui';
import { type FormEvent, useState } from 'react';
import { EntryStepper } from './EntryStepper';
import type { Counter } from './hooks';
import { type Entry, maxProgress, maxVolumes } from './model';
import styles from './EntryPanel.module.css';

interface Props {
  entry: Entry;
  saving: boolean;
  counter: Counter;
  onChange: (value: number) => void;
}

/**
 * Главы или тома манги: «−», «N / M», «+». Глав бывают сотни, и у выходящей манги их число неизвестно, поэтому вместо ряда кнопок — поле, куда вводят номер:
 * оно открывается по нажатию на «N / M».
 */
export function MangaCounter({ entry, saving, counter, onChange }: Props) {
  const { t } = useTranslation('site');
  const [text, setText] = useState<string | null>(null);
  const context = counter === 'progress_volumes' ? 'volumes' : 'manga';
  const value = entry[counter] ?? 0;
  const total = counter === 'progress' ? entry.title.manga?.chapters_total : entry.title.manga?.volumes_total;
  const max = counter === 'progress' ? maxProgress(entry) : maxVolumes(entry);
  const ratio = total == null ? String(value) : t('diary.sheet.ratio', { current: value, total });
  const formId = `${counter}-${entry.title.id}`;
  const next = /^\d{1,5}$/.test(text ?? '') ? Number(text) : null;
  const tooMany = next !== null && next > max;
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (next === null || tooMany) return;
    onChange(next);
    setText(null);
  };
  return (
    <>
      <div className={styles.row}>
        <span className={styles.label}>{t('diary.sheet.episodes', { context })}</span>
        <div className={styles.step}>
          <EntryStepper compact variant="ghost" counter={counter} entry={entry} saving={saving} middle={
            <Button size="sm" variant="ghost" className={styles.count} aria-expanded={text !== null} aria-controls={formId} aria-label={t('diary.sheet.pickOpen', { ratio, context })} onClick={() => setText((v) => (v === null ? String(value) : null))}>{ratio}</Button>
          } />
        </div>
      </div>
      {text !== null && (
        <form id={formId} className={styles.number} onSubmit={submit}>
          <Field className={styles.numberField} label={t('diary.sheet.number', { context })} inputMode="numeric" value={text} onChange={(e) => setText(e.target.value)} onFocus={(e) => e.target.select()} error={tooMany ? t('diary.sheet.tooMany', { max }) : undefined} />
          <Button type="submit" size="sm" variant="fill" disabled={saving || next === null || tooMany}>{t('diary.link.save')}</Button>
        </form>
      )}
    </>
  );
}
