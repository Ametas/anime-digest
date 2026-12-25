import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, FileDrop, Select, SkeletonSettings } from '@anime-hub/ui';
import { type FormEvent, useState } from 'react';
import { Link } from 'react-router';
import { MediaSwitch, useMedia } from '../media';
import { useEntitlements } from '../plan';
import { useSources } from '../search/hooks';
import { useImport } from './hooks';
import { ImportReport } from './ImportReport';
import styles from './Import.module.css';

const FEATURE = 'diary.import';

/** Почему задача не создалась: тариф, файл больше предела, ник не похож на ник. */
function startProblem(error: unknown): string {
  if (error instanceof ApiError && error.code === 'feature_disabled') return 'import.pro';
  if (error instanceof ApiError && error.status === 413) return 'import.error.file_too_big';
  if (error instanceof ApiError && error.status === 400) return 'import.error.bad_nick';
  return 'import.error.other';
}

/** Форма: откуда перенести список (по нику или файлом). Раздел — тот же переключатель, что у дневника; у файла раздел назван в нём самом. */
function ImportForm({ start }: Pick<ReturnType<typeof useImport>, 'start'>) {
  const { t } = useTranslation('site');
  const { media } = useMedia();
  const all = useSources().data?.sources ?? [];
  const sources = all.filter((s) => s.capabilities.user_lists && (media === 'anime' || s.manga));
  const [chosen, setChosen] = useState<string | null>(null);
  const [nick, setNick] = useState('');
  const source = sources.find((s) => s.code === chosen) ?? sources[0];
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (source && nick.trim()) start.mutate({ kind: 'nick', source: source.code, username: nick.trim(), media });
  };
  return (
    <div className={styles.panel}>
      <div><MediaSwitch /></div>
      {source && (
        <form className={styles.form} onSubmit={submit}>
          {sources.length > 1 && <Select label={t('import.source')} options={sources.map((s) => ({ value: s.code, label: s.name }))} value={source.code} onValueChange={setChosen} />}
          <Field label={t('import.nick', { name: source.name })} value={nick} onChange={(e) => setNick(e.target.value)} maxLength={64} autoComplete="off" autoCapitalize="none" spellCheck={false} />
          <p className={styles.hint}>{t(`import.how.${source.code}`, { context: media, defaultValue: t('import.how.other') })}</p>
          <Button type="submit" variant="fill" loading={start.isPending} disabled={!nick.trim()}>{t('import.start')}</Button>
        </form>
      )}
      <section className={styles.form} aria-label={t('import.file.title')}>
        <h3 className={styles.title}>{t('import.file.title')}</h3>
        <FileDrop label={t('import.file.pick')} accept=".xml,.gz" disabled={start.isPending} onFiles={([file]) => file && start.mutate({ kind: 'file', file })}>
          <b>{t('import.file.pick')}</b>
          <span>{t('import.file.types')}</span>
        </FileDrop>
        <p className={styles.hint}>{t('import.file.how')}</p>
      </section>
      {start.isError && <p role="alert" className={styles.problem}>{t(startProblem(start.error))}</p>}
      <p className={styles.hint}>{t('import.rules', { context: media })}</p>
    </div>
  );
}

/** Перенос списка из другого сервиса: форма, ход и итог. Доступен ли импорт на тарифе, говорит API. */
export function ImportPanel() {
  const { t } = useTranslation('site');
  const plan = useEntitlements();
  const { job, pending, start, reset } = useImport();
  if (job) return <ImportReport job={job} onReset={reset} />;
  if (pending || plan.isPending) return <SkeletonSettings rows={3} aria-label={t('settings.loading')} />;
  const allowed = plan.data?.features.find((f) => f.key === FEATURE)?.enabled ?? true;
  if (!allowed) {
    return (
      <div className={styles.panel}>
        <p>{t('import.pro')}</p>
        <div><Button asChild variant="fill"><Link to="/pro">{t('import.plans')}</Link></Button></div>
      </div>
    );
  }
  return <ImportForm start={start} />;
}
