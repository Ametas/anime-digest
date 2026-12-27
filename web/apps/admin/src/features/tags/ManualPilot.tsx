import { useTranslation } from '@anime-hub/i18n';
import { Button, Field } from '@anime-hub/ui';
import { useState } from 'react';
import type { AdminError } from '../../api';
import { useManualImport, useManualInstructions, useManualNext } from './hooks';
import styles from './Tags.module.css';

/** Кнопка «скопировать» с запасом: если буфер недоступен, поле остаётся выделяемым вручную. */
function CopyButton({ text }: { text: string }) {
  const { t } = useTranslation('admin');
  const [done, setDone] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setDone(true);
    } catch {
      setDone(false);
    }
  };
  return <Button type="button" variant="ghost" size="sm" onClick={() => void copy()}>{done ? t('tags.manual.copied') : t('tags.manual.copy')}</Button>;
}

/**
 * Ручной пилот словаря v3, когда API поставщика недоступен: инструкцию и порции карточек копируют в чат с любой моделью, а её ответ вставляют обратно.
 * Разбор строгий (чужие ключи отбрасываются и считаются), результат сохраняется прогоном `manual:<метка>` рядом с боевыми тегами v2.
 */
export function ManualPilot() {
  const { t } = useTranslation('admin');
  const instructions = useManualInstructions();
  const next = useManualNext();
  const imp = useManualImport();
  const [heads, setHeads] = useState('300');
  const [size, setSize] = useState('40');
  const [answer, setAnswer] = useState('');
  const [label, setLabel] = useState('gpt');
  const num = (v: string, fallback: number) => Math.max(1, Math.floor(Number(v)) || fallback);
  const error = (instructions.error ?? next.error ?? imp.error) as AdminError | null;
  const r = imp.data;
  return (
    <section className={styles.batch} aria-label={t('tags.manual.title')}>
      <h3 className={styles.batchTitle}>{t('tags.manual.title')}</h3>
      <p className={styles.hint}>{t('tags.manual.hint')}</p>
      <div className={styles.form}>
        <Field label={t('tags.manual.heads')} type="number" min={1} value={heads} onChange={(e) => setHeads(e.target.value)} />
        <Field label={t('tags.manual.size')} type="number" min={1} max={100} value={size} onChange={(e) => setSize(e.target.value)} />
        <Button type="button" variant="ghost" loading={instructions.isPending} onClick={() => instructions.mutate()}>{t('tags.manual.instructions')}</Button>
        <Button type="button" variant="ghost" loading={next.isPending} onClick={() => { imp.reset(); next.mutate({ sampleHeads: num(heads, 300), limit: Math.min(100, num(size, 40)) }); }}>{t('tags.manual.next')}</Button>
      </div>
      {instructions.data && (
        <div className={styles.manualBlock}>
          <Field multiline readOnly rows={6} label={t('tags.manual.instructionsLabel')} value={instructions.data.text} onFocus={(e) => e.currentTarget.select()} />
          <CopyButton text={instructions.data.text} />
        </div>
      )}
      {next.data && (
        <div className={styles.manualBlock}>
          <p className={styles.hint} role="status">{next.data.count > 0 ? t('tags.manual.remaining', { count: next.data.count, total: next.data.remaining }) : t('tags.manual.done')}</p>
          {next.data.count > 0 && (
            <>
              <Field multiline readOnly rows={8} label={t('tags.manual.cardsLabel')} value={next.data.text} onFocus={(e) => e.currentTarget.select()} />
              <CopyButton text={next.data.text} />
            </>
          )}
        </div>
      )}
      <div className={styles.manualBlock}>
        <Field multiline rows={6} label={t('tags.manual.answer')} value={answer} onChange={(e) => setAnswer(e.target.value)} />
        <Field label={t('tags.manual.label')} value={label} onChange={(e) => setLabel(e.target.value)} />
        <Button type="button" loading={imp.isPending} disabled={answer.trim() === ''} onClick={() => imp.mutate({ text: answer, label }, { onSuccess: () => { setAnswer(''); next.reset(); } })}>{t('tags.manual.import')}</Button>
        {r && <p className={styles.hint} role="status">{t('tags.manual.result', { stored: r.stored, dropped: r.dropped_tags, skipped: r.skipped_ids, bad: r.bad_lines })}</p>}
      </div>
      {error && <p role="alert" className={styles.error}>{t('tags.start.error', { detail: error.message })}</p>}
    </section>
  );
}
