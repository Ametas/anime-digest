import { ApiError } from '@anime-hub/api/admin';
import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, Chip, Field, FormGrid, Panel, Segmented, Select, toast } from '@anime-hub/ui';
import { useEffect, useState } from 'react';
import { SureButton } from '../../shared/SureButton';
import styles from './Editorial.module.css';
import { type Rubric, type EditorialSettings, type EditorialStatus, EDITORIAL_PROMPT_LIMIT, useEditorialBusy, useGenerateEditorial, useSaveEditorial } from './useEditorial';

const NONE = '__none__';
// Дни по ISO: 1 — понедельник. 2024-01-01 — понедельник, подпись дня берём из даты через `Intl`.
const WEEK = [1, 2, 3, 4, 5, 6, 7].map((iso) => ({ iso, date: `2024-01-0${iso}` }));

/** Рубрики, которые целиком пишет модель. */
const written: Rubric[] = ['thoughts', 'recap', 'news', 'details', 'microscope'];

/** Рубрики, для которых модель читает источники: статьи или новости. */
const reading: Rubric[] = ['news', 'details', 'microscope'];

/** Дни недели, в которые автосбор ищет материал. Последний день снять нельзя: для остановки есть ручной режим. */
function Weekdays({ value, onChange }: { value: number[]; onChange: (next: number[]) => void }) {
  const { t } = useTranslation('admin');
  const { weekday } = useFormat();
  return (
    <div role="group" aria-label={t('editorial.settings.weekdays')} className={`${styles.toggle} ${styles.wide}`}>
      <span className={styles.hint}>{t('editorial.settings.weekdays')}</span>
      {WEEK.map(({ iso, date }) => {
        const on = value.includes(iso);
        return (
          <Chip key={iso} pressed={on} disabled={on && value.length === 1}
            onPressedChange={(next) => onChange(next ? [...value, iso].sort() : value.filter((d) => d !== iso))}>
            {weekday(date)}
          </Chip>
        );
      })}
    </div>
  );
}

/** Настройки редакции: режим автосбора, модель и автор (шаблон и маскот дня — пустые значения), подсказка модели. */
export function SettingsPanel({ data, onDirty }: { data: EditorialStatus; /** Есть ли несохранённые правки: сборка берёт только сохранённое. */ onDirty?: (dirty: boolean) => void }) {
  const busy = useEditorialBusy();
  const { t } = useTranslation('admin');
  const save = useSaveEditorial(data.rubric);
  const [changes, setDraft] = useState<Partial<EditorialSettings>>({});
  const draft = { ...data.settings, ...changes };
  const patch = (next: Partial<EditorialSettings>) => setDraft((d) => ({ ...d, ...next }));
  const dirty = (Object.keys(changes) as (keyof EditorialSettings)[]).some((k) => JSON.stringify(changes[k]) !== JSON.stringify(data.settings[k]));
  useEffect(() => { onDirty?.(dirty); }, [dirty, onDirty]);
  // свой пост не собирается сам: расписание к нему не относится
  const scheduled = data.rubric !== 'note';
  // рассуждения целиком пишет модель, шаблона у них нет
  const modelHint = written.includes(data.rubric) ? 'editorial.topics.modelHint'
    : scheduled ? 'editorial.settings.modelHint' : 'editorial.note.modelHint';
  return (
    <Panel title={t(`editorial.rubrics.${data.rubric}`)} aside={t('editorial.settings.aside')} flow>
      <p className={styles.hint}>{t(scheduled ? 'editorial.settings.schedule' : 'editorial.note.schedule', { start: data.collect_hour, end: data.publish_hour })}</p>
      <FormGrid aria-label={t(`editorial.rubrics.${data.rubric}`)} onSubmit={(event) => {
        event.preventDefault();
        if (!busy) save.mutate(draft, { onSuccess: () => { setDraft((current) => current === changes ? {} : current); toast(t('editorial.settings.saved')); }, onError: () => toast(t('editorial.error')) });
      }} actions={<Button type="submit" variant="fill" disabled={busy} loading={save.isPending}>{t('editorial.settings.save')}</Button>}>
        {scheduled && <Select label={t('editorial.settings.mode.label')} value={draft.mode}
          onValueChange={(v) => patch({ mode: v as EditorialSettings['mode'] })}
          options={[
            { value: 'moderated', label: t('editorial.settings.mode.moderated') },
            { value: 'auto', label: t('editorial.settings.mode.auto') },
            { value: 'manual', label: t('editorial.settings.mode.manual') },
          ]} />}
        <Select label={t('editorial.settings.model.label')} value={draft.model ?? NONE}
          onValueChange={(v) => patch({ model: v === NONE ? null : v })}
          options={[{ value: NONE, label: t('editorial.settings.model.template') }, ...data.models.map((m) => ({ value: m, label: m }))]} />
        {reading.includes(data.rubric) && <Select label={t('editorial.settings.reader.label')} value={draft.reader ?? NONE}
          onValueChange={(v) => patch({ reader: v === NONE ? null : v })}
          options={[{ value: NONE, label: t('editorial.settings.reader.same') }, ...data.models.map((m) => ({ value: m, label: m }))]} />}
        <Select label={t('editorial.settings.author.label')} value={draft.author ?? NONE}
          onValueChange={(v) => patch({ author: v === NONE ? null : v })}
          options={[{ value: NONE, label: t('editorial.settings.author.mascot') }, ...data.authors.map((a) => ({ value: a, label: a }))]} />
        {scheduled && <Weekdays value={draft.weekdays} onChange={(weekdays) => patch({ weekdays })} />}
        <div className={styles.wide}><Field multiline label={t('editorial.settings.prompt')} maxLength={EDITORIAL_PROMPT_LIMIT} rows={4}
          value={draft.prompt} onChange={(e) => patch({ prompt: e.target.value })} placeholder={t('editorial.settings.promptHint')} /></div>
      </FormGrid>
      <p className={styles.hint}>{t(modelHint)}{reading.includes(data.rubric) && ` ${t('editorial.settings.reader.hint')}`}</p>
      {scheduled && draft.mode === 'auto' && <p className={styles.warn} role="status">{t('editorial.settings.autoHint', { end: data.publish_hour })}</p>}
    </Panel>
  );
}

/** Запуск сборки: тест (без публикации) или реальный черновик с модерацией в Telegram. */
/** Куда идёт выпуск: тест в чат модерации, черновик на одобрение или сразу в канал. */
type Destination = 'test' | 'draft' | 'now';

export function GeneratePanel({ rubric, model, unsaved = false }: { rubric: Rubric; /** Модель из сохранённых настроек. */ model: string | null; unsaved?: boolean }) {
  const busy = useEditorialBusy();
  const { t } = useTranslation('admin');
  const run = useGenerateEditorial(rubric);
  const [day, setDay] = useState('');
  const [to, setTo] = useState<Destination>('test');
  const test = to === 'test';
  const conflict = run.error instanceof ApiError && run.error.status === 409
    ? run.error.code === 'editorial_already_exists' ? 'alreadyExists'
      : rubric !== 'binge' ? `none.${rubric}`
        : test && !day ? 'emptyCatalog' : test ? 'emptyDay' : 'emptyDraft'
    : null;
  const submit = () => {
    if (busy) return;
    run.mutate({ day: test && day ? day : null, test, now: to === 'now' }, {
      onSuccess: () => toast(t(`editorial.generate.${to}Sent`)),
      onError: (e) => { if (!(e instanceof ApiError && e.status === 409)) toast(t('editorial.error')); },
    });
  };
  return (
    <Panel title={t('editorial.generate.title')} flow>
      <Segmented size="sm" aria-label={t('editorial.generate.to')} value={to} onValueChange={(next) => { run.reset(); setTo(next); }}
        options={(['test', 'draft', 'now'] as const).map((value) => ({ value, label: t(`editorial.generate.${value}To`) }))} />
      <FormGrid aria-label={t('editorial.generate.title')} onSubmit={(event) => { event.preventDefault(); if (to !== 'now') submit(); }}
        actions={to === 'now'
          ? <SureButton variant="fill" disabled={busy && !run.isPending} loading={run.isPending} onConfirm={submit}
            labels={[t('editorial.generate.now'), t('editorial.generate.nowSure')]} />
          : <Button type="submit" variant={test ? 'outline' : 'fill'} disabled={busy} loading={run.isPending}>{t(`editorial.generate.${to}`)}</Button>}>
        {test && <Field label={t('editorial.generate.day')} type="date" disabled={run.isPending} value={day} onChange={(e) => { run.reset(); setDay(e.target.value); }} placeholder={t('editorial.generate.dayHint')} />}
      </FormGrid>
      <p className={styles.hint} role="status">{t(`editorial.generate.${to}Hint`)}{test && rubric === 'binge' && ` ${t('editorial.generate.exampleHint')}`}</p>
      <p className={model ? styles.hint : styles.warn}>{model ? t('editorial.generate.model', { model }) : t(written.includes(rubric) ? 'editorial.generate.needModel' : 'editorial.generate.noModel')}</p>
      {unsaved && <p className={styles.warn} role="status">{t('editorial.generate.unsaved')}</p>}
      {conflict && <p className={styles.warn} role="alert">{t(`editorial.generate.${conflict}`)}</p>}
    </Panel>
  );
}
