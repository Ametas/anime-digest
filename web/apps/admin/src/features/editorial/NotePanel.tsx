import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, FormGrid, Panel, Select, Switch, toast } from '@anime-hub/ui';
import { useState } from 'react';
import { TitlePicker } from '../awards';
import styles from './Editorial.module.css';
import { type Channel, type EditorialNote, type EditorialStatus, useEditorialBusy, useSendNote } from './useEditorial';

const NONE = '__none__';
const SECTIONS: EditorialNote['section'][] = ['details', 'microscope', 'news', 'other'];
const HEADLINE = 120;
const TEXT = 3000;

type Draft = Omit<EditorialNote, 'title_id' | 'test' | 'channel'> & { title: { id: number; name: string } | null };
const empty: Draft = { section: 'details', headline: '', text: '', source: '', voice: false, author: null, title: null };

/** «Свой пост»: готовый текст или заметки для пересказа голосом маскота. Тест оставляет форму, черновик очищает. */
export function NotePanel({ channel, data }: { channel: Channel; data: EditorialStatus }) {
  const { t } = useTranslation('admin');
  const busy = useEditorialBusy();
  const send = useSendNote();
  const [draft, setDraft] = useState(empty);
  const patch = (next: Partial<Draft>) => setDraft((d) => ({ ...d, ...next }));
  const submit = (test: boolean) => {
    if (busy) return;
    const { title, ...body } = draft;
    send.mutate({ ...body, channel, source: draft.source?.trim() || null, title_id: title?.id ?? null, test }, {
      onSuccess: () => { if (!test) setDraft(empty); toast.success(t(test ? 'editorial.generate.testSent' : 'editorial.generate.draftSent')); },
      onError: () => toast.error(t('editorial.note.error')),
    });
  };
  return (
    <Panel title={t('editorial.note.title')} flow>
      {draft.title
        ? (
          <div className={styles.toggle}>
            <span>{t('editorial.note.attached', { name: draft.title.name })}</span>
            <Button size="sm" variant="outline" onClick={() => patch({ title: null })}>{t('editorial.note.detach')}</Button>
          </div>
        )
        : (
          <>
            <p className={styles.hint}>{t('editorial.note.attachHint')}</p>
            <TitlePicker media={channel} actionLabel={t('editorial.note.attach')} blocked={() => null}
              onPick={(item) => patch({ title: { id: item.title_id, name: item.name } })} />
          </>
        )}
      <FormGrid aria-label={t('editorial.note.title')} onSubmit={(event) => { event.preventDefault(); submit(true); }}
        actions={<>
          <Button type="submit" variant="outline" disabled={busy} loading={send.isPending && send.variables.test}>{t('editorial.generate.test')}</Button>
          <Button type="button" variant="fill" disabled={busy} loading={send.isPending && !send.variables.test}
            onClick={(event) => { if (event.currentTarget.form?.reportValidity()) submit(false); }}>{t('editorial.generate.draft')}</Button>
        </>}>
        <Select label={t('editorial.note.section')} value={draft.section} onValueChange={(v) => patch({ section: v as Draft['section'] })}
          options={SECTIONS.map((value) => ({ value, label: t(value === 'microscope' && channel === 'manga' ? 'editorial.rubrics.manga_microscope' : `editorial.note.sections.${value}`) }))} />
        <Select label={t('editorial.settings.author.label')} value={draft.author ?? NONE} onValueChange={(v) => patch({ author: v === NONE ? null : v })}
          options={[{ value: NONE, label: t('editorial.note.authorDefault') }, ...data.authors.map((a) => ({ value: a, label: a }))]} />
        <Field label={t('editorial.note.headline')} required minLength={3} maxLength={HEADLINE} value={draft.headline}
          onChange={(e) => patch({ headline: e.target.value })} />
        <Field label={t('editorial.note.source')} type="url" pattern="https://.+" maxLength={500} value={draft.source ?? ''}
          onChange={(e) => patch({ source: e.target.value })} placeholder={t('editorial.note.sourceHint')} />
        <div className={`${styles.toggle} ${styles.wide}`}>
          <Switch aria-label={t('editorial.note.voice')} checked={draft.voice} onCheckedChange={(voice) => patch({ voice })} />
          <span>{t('editorial.note.voice')}</span>
        </div>
        <p className={`${styles.hint} ${styles.wide}`} role="status">{t(draft.voice ? 'editorial.note.voiceHint' : 'editorial.note.textHint')}</p>
        {draft.voice && data.settings.model == null && <p className={`${styles.warn} ${styles.wide}`} role="alert">{t('editorial.note.noModel')}</p>}
        <div className={styles.wide}>
          <Field multiline label={t(draft.voice ? 'editorial.note.notes' : 'editorial.note.text')} rows={8} required minLength={20} maxLength={TEXT}
            value={draft.text} onChange={(e) => patch({ text: e.target.value })} />
        </div>
      </FormGrid>
    </Panel>
  );
}
