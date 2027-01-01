import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, DataTable, EmptyState, Panel, SkeletonRows } from '@anime-hub/ui';
import { useMoney } from '../../shared/format';
import { SureButton } from '../../shared/SureButton';
import { useRuns, useStop } from './hooks';
import styles from './Opinions.module.css';

const TONE = { running: 'lav', done: 'ok', stopped: 'off', failed: 'bad' } as const;

/** Ход работы: сколько написано, во что обошлось, остановка. */
export function RunsPanel() {
  const { t } = useTranslation('admin');
  const { dateTime } = useFormat();
  const money = useMoney(2);
  const runs = useRuns();
  const stop = useStop();
  const items = runs.data ?? [];
  const last = items[0];
  return (
    <Panel title={t('opinions.runs.title')} flow>
      {runs.isPending && <SkeletonRows rows={2} aria-label={t('common.loading')} />}
      {runs.isSuccess && items.length === 0 && <EmptyState title={t('opinions.runs.empty')} />}
      {items.length > 0 && (
        <DataTable
          aria-label={t('opinions.runs.title')}
          minWidth={620}
          columns={[
            { key: 'id', label: '№', numeric: true },
            { key: 'model', label: t('opinions.start.model') },
            { key: 'status', label: t('opinions.runs.status') },
            { key: 'progress', label: t('opinions.runs.progress'), numeric: true },
            { key: 'cost', label: t('opinions.runs.cost'), numeric: true },
            { key: 'when', label: t('opinions.runs.when') },
          ]}
          rows={items.map((r) => ({
            key: String(r.id),
            cells: [
              r.id,
              r.model,
              <Badge key="s" tone={TONE[r.status]}>{t(`opinions.runs.statuses.${r.status}`)}</Badge>,
              `${r.done} / ${r.planned}${r.failed ? ` (${t('opinions.runs.failed', { n: r.failed })})` : ''}`,
              money(r.cost),
              dateTime(r.created_at),
            ],
          }))}
        />
      )}
      {last?.error && <p className={styles.error}>{t('opinions.runs.lastError', { id: last.id, detail: last.error })}</p>}
      {last?.status === 'running' && (
        <div><SureButton variant="ghost" loading={stop.isPending} labels={[t('opinions.runs.stop'), t('opinions.runs.stopSure')]} onConfirm={() => stop.mutate(last.id)} /></div>
      )}
    </Panel>
  );
}
