import { useFormat, useTranslation } from '@anime-hub/i18n';
import { DataTable, Panel, Select, SkeletonTiles, Stat } from '@anime-hub/ui';
import { useState } from 'react';
import { useMoney, usePercent } from '../../shared/format';
import { Tiles } from '../../shared/Tiles';
import { useRunMetrics, useTagRuns } from './hooks';
import styles from './Tags.module.css';

const NONE = 'none';

/** Метрики прогона: что видно без проверки, точность по вашей проверке, согласованность с другим прогоном и польза тегов против жанров. */
export function MetricsPanel({ runId }: { runId: number }) {
  const { t, i18n } = useTranslation('admin');
  const { number } = useFormat();
  const money = useMoney();
  const percent = usePercent();
  const [compare, setCompare] = useState(NONE);
  const runs = useTagRuns();
  const q = useRunMetrics(runId, compare === NONE ? null : Number(compare));
  const dec = new Intl.NumberFormat(i18n.language, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  const corr = (v: number | null | undefined) => (v == null ? '—' : dec.format(v));
  const others = (runs.data ?? []).filter((r) => r.id !== runId);
  const m = q.data;
  return (
    <Panel title={t('tags.metrics.title', { id: runId })} flow>
      {q.isPending && <SkeletonTiles count={6} compact aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('arena.loadFailed')}</p>}
      {m && (
        <>
          <Tiles dense>
            <Stat compact label={t('tags.metrics.titles')} value={number(m.titles)} hint={m.failed ? t('tags.metrics.failed', { n: m.failed }) : undefined} />
            <Stat compact label={t('tags.metrics.unknown')} value={number(m.unknown)} />
            <Stat compact label={t('tags.metrics.avgTags')} value={m.avg_tags == null ? '—' : dec.format(m.avg_tags)} />
            <Stat compact label={t('tags.metrics.memory')} value={percent(m.memory_share)} hint={t('tags.metrics.memoryHint')} />
            <Stat compact label={t('tags.metrics.cost')} value={money(m.cost)} hint={t('tags.metrics.perTitle', { value: money(m.cost_per_title) })} />
            <Stat
              compact
              label={t('tags.metrics.cache')}
              value={percent(m.cache_share)}
              hint={t('tags.metrics.cacheHint', { input: m.avg_input_tokens == null ? '—' : number(Math.round(m.avg_input_tokens)), output: m.avg_output_tokens == null ? '—' : number(Math.round(m.avg_output_tokens)) })}
            />
            <Stat compact label={t('tags.metrics.precision')} value={percent(m.precision)} hint={t('tags.metrics.reviewed', { titles: m.reviewed_titles, tags: m.tags_reviewed })} />
            {m.predictability && (
              <Stat
                compact
                label={t('tags.metrics.predict')}
                value={`${corr(m.predictability.tags_corr)} / ${corr(m.predictability.genres_corr)}`}
                hint={t('tags.metrics.predictHint', { n: m.predictability.rated_titles })}
              />
            )}
          </Tiles>
          {m.error_reasons.length > 0 && (
            <DataTable
              aria-label={t('tags.metrics.errors')}
              minWidth={420}
              columns={[
                { key: 'reason', label: t('tags.metrics.errorReason') },
                { key: 'count', label: t('tags.metrics.errorCount'), numeric: true },
              ]}
              rows={m.error_reasons.map((r) => ({ key: r.reason, cells: [r.reason, number(r.count)] }))}
            />
          )}
          <Select
            label={t('tags.metrics.compare')}
            options={[{ value: NONE, label: t('tags.metrics.compareNone') }, ...others.map((r) => ({ value: String(r.id), label: `№ ${r.id} · ${r.model}${r.effort ? ` · ${r.effort}` : ''}` }))]}
            value={compare}
            onValueChange={setCompare}
          />
          {m.agreement && (
            <p className={styles.meta} role="status">
              {t('tags.metrics.agreement', { run: m.agreement.with_run, titles: m.agreement.common_titles, flags: percent(m.agreement.flags_jaccard), levels: percent(m.agreement.level_exact) })}
            </p>
          )}
          {m.precision_by_tag.length > 0 && (
            <DataTable
              aria-label={t('tags.metrics.byTag')}
              minWidth={420}
              columns={[
                { key: 'tag', label: t('tags.metrics.tag') },
                { key: 'ok', label: t('tags.metrics.ok'), numeric: true },
                { key: 'wrong', label: t('tags.metrics.wrong'), numeric: true },
              ]}
              rows={m.precision_by_tag.slice(0, 12).map((p) => ({ key: p.tag, cells: [p.ru, number(p.ok), number(p.wrong)] }))}
            />
          )}
          {m.missing_notes.length > 0 && (
            <ul className={styles.notes} aria-label={t('tags.metrics.missing')}>
              {m.missing_notes.map((n) => <li key={n.title}><b>{n.title}:</b> {n.missing}</li>)}
            </ul>
          )}
        </>
      )}
    </Panel>
  );
}
