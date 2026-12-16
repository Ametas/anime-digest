import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, Panel, Stat } from '@anime-hub/ui';
import { Tiles } from '../../shared/Tiles';
import { useCoWatch, useStartCoWatch } from './hooks';
import styles from './Recs.module.css';

/**
 * «С этим смотрят» (пилот): списки похожих тайтлов Shikimori для вашего дневника. Загрузка по кнопке (сотни запросов через общий лимит источника),
 * свежие списки не перезапрашиваются. После загрузки оценка ниже показывает варианты с этим сигналом.
 */
export function CoWatchPanel() {
  const { t } = useTranslation('admin');
  const { number } = useFormat();
  const status = useCoWatch();
  const start = useStartCoWatch();
  const s = status.data;
  return (
    <Panel title={t('recs.coWatch.title')} aside={t('recs.coWatch.aside')} flow>
      <p className={styles.hint}>{t('recs.coWatch.how')}</p>
      {s && (
        <Tiles dense>
          <Stat compact label={t('recs.coWatch.titles')} value={number(s.titles)} />
          <Stat compact label={t('recs.coWatch.fetched')} value={number(s.fetched)} />
          <Stat compact label={t('recs.coWatch.withList')} value={number(s.with_list)} />
          <Stat compact label={t('recs.coWatch.links')} value={number(s.links)} />
          {s.queued > 0 && (
            <Stat compact label={t('recs.coWatch.progress')} value={`${number(s.processed)} / ${number(s.queued)}`} hint={t('recs.coWatch.failedN', { count: s.failed })} />
          )}
        </Tiles>
      )}
      {s?.last_error && (
        <p className={styles.hint} role="status">
          {t(s.stopped ? 'recs.coWatch.stopped' : 'recs.coWatch.lastError', { error: s.last_error })}
        </p>
      )}
      <div className={styles.controls}>
        <Button loading={start.isPending || s?.running} disabled={!s || s.running || s.fetched >= s.titles} onClick={() => start.mutate()}>
          {s?.running ? t('recs.coWatch.running') : t('recs.coWatch.start')}
        </Button>
      </div>
      {(status.isError || start.isError) && <p className={styles.error} role="alert">{t('recs.coWatch.failed')}</p>}
    </Panel>
  );
}
