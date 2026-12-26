import { useTranslation } from '@anime-hub/i18n';
import { Button, Progress, Stat } from '@anime-hub/ui';
import { Link } from 'react-router';
import { withMedia } from '../media/model';
import { type ImportJob, isFinished } from './hooks';
import styles from './Import.module.css';

/** Название источника в тексте; у файла — его имя. */
function useFrom() {
  const { t } = useTranslation('site');
  return (job: ImportJob) => t(`import.from.${job.source}`, { name: job.username, defaultValue: `${job.source} · ${job.username}` });
}

/** Почему не вышло: понятный текст по коду ошибки. У «источник недоступен» один текст на всех, у пустого файла — свой. */
function useProblem() {
  const { t } = useTranslation('site');
  return (job: ImportJob) => {
    const code = job.error ?? '';
    const key = code.endsWith('_unavailable') ? 'unavailable' : code === 'empty_list' && job.source === 'file' ? 'empty_file' : code;
    return t(`import.error.${key}`, { nick: job.username, defaultValue: t('import.error.other') });
  };
}

/** Ход импорта и итог: что добавлено, что уже было, чего нет и сколько не поместилось в лимит тарифа. */
export function ImportReport({ job, onReset }: { job: ImportJob; onReset: () => void }) {
  const { t } = useTranslation('site');
  const from = useFrom();
  const problem = useProblem();
  const failed = job.status === 'failed';
  const finished = isFinished(job);
  const percent = job.total > 0 ? Math.round((job.processed / job.total) * 100) : 0;
  const counts = [
    { key: 'added', value: job.added }, { key: 'skipped', value: job.skipped }, { key: 'skipped_adult', value: job.skipped_adult }, { key: 'not_found', value: job.not_found },
  ];
  return (
    <div className={styles.panel}>
      <div role="status">
        <h3 className={styles.title}>{t(failed ? 'import.failed' : finished ? 'import.done' : 'import.running', { context: job.media })}</h3>
        <p className={styles.hint}>{from(job)}</p>
      </div>
      {failed && <p role="alert" className={styles.problem}>{problem(job)}</p>}
      {!failed && (
        <>
          <Progress value={finished ? 100 : percent} aria-label={t('import.progress')} />
          {!finished && <p className={styles.hint}>{job.total > 0 ? t('import.of', { done: job.processed, total: job.total }) : t('import.loading')} {t('import.background')}</p>}
          {job.total > 0 && <div className={styles.counts}>{counts.map((c) => <Stat key={c.key} compact tone="deep" label={t(`import.count.${c.key}`, { context: job.media })} value={String(c.value)} />)}</div>}
        </>
      )}
      {job.over_limit > 0 && <p className={styles.problem}>{t('import.overLimit', { count: job.over_limit })} <Link to="/pro">{t('import.plans')}</Link></p>}
      {finished && (
        <div className={styles.actions}>
          {job.added > 0 && <Button asChild variant="fill"><Link to={withMedia('/diary', job.media)}>{t('import.open')}</Link></Button>}
          <Button onClick={onReset}>{t(failed ? 'import.retry' : 'import.again')}</Button>
        </div>
      )}
    </div>
  );
}
