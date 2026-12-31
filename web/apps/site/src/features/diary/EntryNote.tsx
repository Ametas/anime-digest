import { useTranslation } from '@anime-hub/i18n';
import { Button, Field } from '@anime-hub/ui';
import { useState } from 'react';
import { VoiceInput } from '../speech';
import { usePatchEntry } from './hooks';
import styles from './EntryNote.module.css';

// API считает символы Unicode после trim, включая переносы между абзацами.
const MAX_NOTE = 1000;

export function EntryNote({ id, saved }: { id: number; saved: string }) {
  const { t } = useTranslation('site');
  const patch = usePatchEntry(id);
  const [draft, setDraft] = useState<{ base: string; text: string }>();
  const [failed, setFailed] = useState(false);
  const value = draft?.text ?? saved;
  const length = Array.from(value.trim()).length;
  const conflict = draft && draft.base !== saved && !patch.isPending;
  function edit(text: string) {
    setFailed(false);
    setDraft({ text, base: draft?.base ?? saved });
  }
  function cancel() {
    setDraft(undefined);
    setFailed(false);
  }
  function save() {
    setFailed(false);
    patch.mutate({ titleId: id, body: { note: value.trim() || null } }, { onSuccess: cancel, onError: () => setFailed(true) });
  }
  return (
    <section className={styles.note}>
      <h4>{t('entryNote.title')}</h4>
      {!draft && saved && <p className={styles.text}>{saved}</p>}
      {draft && (
        <Field multiline rows={4} label={t('entryNote.title')} hideLabel value={value} disabled={patch.isPending}
          onChange={(e) => edit(e.target.value)} error={length > MAX_NOTE ? t('speech.limit', { max: MAX_NOTE }) : undefined} />
      )}
      <div className={styles.actions}>
        {!draft && <Button size="sm" onClick={() => edit(saved)}>{t(saved ? 'entryNote.edit' : 'entryNote.add')}</Button>}
        {!patch.isPending && <VoiceInput kind="note" current={value} max={MAX_NOTE} apply={edit} />}
        {draft && <>
          <Button size="sm" variant={length ? 'fill' : 'danger'} loading={patch.isPending}
            disabled={conflict || length > MAX_NOTE || value.trim() === saved} onClick={save}>
            {t(length || !saved ? 'entryNote.save' : 'entryNote.clear')}
          </Button>
          <Button size="sm" variant="ghost" disabled={patch.isPending} onClick={cancel}>{t('speech.cancel')}</Button>
          <span className={styles.count}>{t('entryNote.count', { length, max: MAX_NOTE })}</span>
        </>}
      </div>
      {(conflict || failed) && <p role="alert">{t(conflict ? 'entryNote.conflict' : 'entryNote.failed')}</p>}
    </section>
  );
}
