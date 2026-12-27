import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, DataTable, EmptyState, Field, Panel, Select, SkeletonRows } from '@anime-hub/ui';
import { useState } from 'react';
import { useMoney } from '../../shared/format';
import { EFFORTS } from '../arena/SettingsPanel';
import type { AdminError } from '../../api';
import { BatchForm } from './BatchForm';
import { ManualPilot } from './ManualPilot';
import { useStartRun, useTagRuns, useTagsOverview } from './hooks';
import styles from './Tags.module.css';

const DEFAULT = 'default';

function StartForm() {
  const { t } = useTranslation('admin');
  const overview = useTagsOverview();
  const start = useStartRun();
  const [model, setModel] = useState('');
  const [effort, setEffort] = useState(DEFAULT);
  const [diary, setDiary] = useState('30');
  const [random, setRandom] = useState('30');
  const models = overview.data?.models ?? [];
  const chosen = model || models[0] || '';
  const error = start.error as AdminError | null;
  const effortOptions = [{ value: DEFAULT, label: t('arena.settings.default') }, ...EFFORTS.map((e) => ({ value: e, label: t(`arena.settings.effort.${e}`) }))];
  return (
    <form
      className={styles.form}
      onSubmit={(e) => {
        e.preventDefault();
        start.mutate({ model: chosen, effort: effort === DEFAULT ? null : effort, diary: Number(diary), random: Number(random) });
      }}
    >
      <Select label={t('tags.start.model')} options={models.map((m) => ({ value: m, label: m }))} value={chosen} onValueChange={setModel} />
      <Select label={t('tags.start.effort')} options={effortOptions} value={effort} onValueChange={setEffort} />
      <Field label={t('tags.start.diary')} type="number" min={0} max={300} value={diary} onChange={(e) => setDiary(e.target.value)} />
      <Field label={t('tags.start.random')} type="number" min={0} max={300} value={random} onChange={(e) => setRandom(e.target.value)} />
      <Button type="submit" loading={start.isPending} disabled={!chosen || Number(diary) + Number(random) < 1}>{t('tags.start.go')}</Button>
      {error && <p role="alert" className={styles.error}>{t('tags.start.error', { detail: error.message })}</p>}
      {overview.data && <p className={styles.hint}>{t('tags.start.left', { left: overview.data.titles_left_today, max: overview.data.max_run_titles })}</p>}
    </form>
  );
}

/** Запуск прогона разметки и список прогонов; клик по строке открывает прогон на проверку. */
export function RunsPanel({ selected, onOpen }: { selected: number | null; onOpen: (id: number) => void }) {
  const { t } = useTranslation('admin');
  const { dateTime } = useFormat();
  const money = useMoney();
  const runs = useTagRuns();
  const items = runs.data ?? [];
  const tone = (s: string) => (s === 'done' ? 'ok' : s === 'failed' ? 'bad' : 'warn');
  return (
    <Panel title={t('tags.title')} aside={t('tags.aside')} flow>
      <StartForm />
      <BatchForm />
      <ManualPilot />
      {runs.isPending && <SkeletonRows rows={2} aria-label={t('common.loading')} />}
      {runs.data && items.length === 0 && <EmptyState title={t('tags.noRuns')} />}
      {items.length > 0 && (
        <DataTable
          aria-label={t('tags.runs')}
          minWidth={620}
          columns={[
            { key: 'id', label: '№', numeric: true },
            { key: 'model', label: t('tags.start.model') },
            { key: 'status', label: t('tags.status') },
            { key: 'progress', label: t('tags.progress'), numeric: true },
            { key: 'cost', label: t('tags.cost'), numeric: true },
            { key: 'when', label: t('arena.when') },
          ]}
          rows={items.map((r) => ({
            key: String(r.id),
            open: true,
            dim: selected !== null && selected !== r.id,
            cells: [
              <Button key="b" variant="row" onClick={() => onOpen(r.id)}>{`№ ${r.id}`}</Button>,
              `${r.model}${r.effort ? ` · ${r.effort}` : ''}${r.mode === 'batch' ? ` · ${t('tags.modes.batch')}` : ''}`,
              <Badge key="s" tone={tone(r.status)}>{t(`tags.statuses.${r.status}`)}</Badge>,
              r.mode === 'batch' && r.status === 'running' && r.done + r.failed === 0
                ? t('tags.batch.waiting', { planned: r.planned })
                : `${r.done + r.failed} / ${r.planned}${r.failed ? ` (${t('tags.failedN', { n: r.failed })})` : ''}`,
              money(r.cost),
              dateTime(r.created_at),
            ],
          }))}
        />
      )}
    </Panel>
  );
}
