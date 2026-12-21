import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, FormGrid, Panel, Select, Switch, toast } from '@anime-hub/ui';
import { useState } from 'react';
import styles from './Editorial.module.css';
import { type EditorialSettings, type EditorialStatus, EDITORIAL_PROMPT_LIMIT, useGenerateEditorial, useSaveEditorial } from './useEditorial';

const NONE = '__none__';

/** Настройки редакции: режим автосбора, модель и автор (шаблон и маскот дня — пустые значения), подсказка модели. */
export function SettingsPanel({ data }: { data: EditorialStatus }) {
  return <SettingsForm key={JSON.stringify(data.settings)} data={data} />;
}

function SettingsForm({ data }: { data: EditorialStatus }) {
  const { t } = useTranslation('admin');
  const save = useSaveEditorial();
  const [draft, setDraft] = useState<EditorialSettings>(data.settings);
  const patch = (next: Partial<EditorialSettings>) => setDraft((d) => ({ ...d, ...next }));
  return (
    <Panel title={t('editorial.settings.title')} aside={t('editorial.settings.aside')} flow>
      <p className={styles.hint}>{t('editorial.settings.schedule')}</p>
      <FormGrid aria-label={t('editorial.settings.title')} onSubmit={(event) => {
        event.preventDefault();
        if (!save.isPending) save.mutate(draft, { onSuccess: () => toast(t('editorial.settings.saved')), onError: () => toast(t('editorial.error')) });
      }} actions={<Button type="submit" variant="fill" loading={save.isPending}>{t('editorial.settings.save')}</Button>}>
        <Select label={t('editorial.settings.mode.label')} value={draft.mode}
          onValueChange={(v) => patch({ mode: v === 'moderated' ? 'moderated' : 'manual' })}
          options={[
            { value: 'moderated', label: t('editorial.settings.mode.moderated') },
            { value: 'manual', label: t('editorial.settings.mode.manual') },
          ]} />
        <Select label={t('editorial.settings.model.label')} value={draft.model ?? NONE}
          onValueChange={(v) => patch({ model: v === NONE ? null : v })}
          options={[{ value: NONE, label: t('editorial.settings.model.template') }, ...data.models.map((m) => ({ value: m, label: m }))]} />
        <Select label={t('editorial.settings.author.label')} value={draft.author ?? NONE}
          onValueChange={(v) => patch({ author: v === NONE ? null : v })}
          options={[{ value: NONE, label: t('editorial.settings.author.mascot') }, ...data.authors.map((a) => ({ value: a, label: a }))]} />
        <Field multiline label={t('editorial.settings.prompt')} maxLength={EDITORIAL_PROMPT_LIMIT} rows={4}
          value={draft.prompt} onChange={(e) => patch({ prompt: e.target.value })} placeholder={t('editorial.settings.promptHint')} />
      </FormGrid>
      <p className={styles.hint}>{t('editorial.settings.modelHint')}</p>
    </Panel>
  );
}

/** Запуск сборки: тест (без публикации, можно выбрать день) или реальный черновик с модерацией в Telegram — всегда сегодня по Москве. */
export function GeneratePanel() {
  const { t } = useTranslation('admin');
  const run = useGenerateEditorial();
  const [day, setDay] = useState('');
  const [test, setTest] = useState(true);
  const submit = () => {
    if (run.isPending) return;
    run.mutate({ day: test ? day || null : null, test }, {
      onSuccess: () => toast(t(test ? 'editorial.generate.testSent' : 'editorial.generate.draftSent')),
      onError: () => toast(t('editorial.error')),
    });
  };
  return (
    <Panel title={t('editorial.generate.title')} flow>
      <FormGrid aria-label={t('editorial.generate.title')} onSubmit={(event) => { event.preventDefault(); submit(); }}
        actions={<Button type="submit" variant={test ? 'outline' : 'fill'} loading={run.isPending}>{t(test ? 'editorial.generate.test' : 'editorial.generate.draft')}</Button>}>
        {test && <Field label={t('editorial.generate.day')} type="date" value={day} onChange={(e) => setDay(e.target.value)} placeholder={t('editorial.generate.dayHint')} />}
      </FormGrid>
      <div className={styles.toggle}>
        <Switch aria-label={t('editorial.generate.testLabel')} checked={test} onCheckedChange={setTest} />
        <span>{t('editorial.generate.testLabel')}</span>
      </div>
      <p className={styles.hint} role="status">{t(test ? 'editorial.generate.testHint' : 'editorial.generate.draftHint')}</p>
      {!test && <p className={styles.warn} role="alert">{t('editorial.generate.todayOnly')}</p>}
    </Panel>
  );
}

