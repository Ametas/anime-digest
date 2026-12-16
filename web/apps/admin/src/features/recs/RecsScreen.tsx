import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, DataTable, Panel, Select, SkeletonTiles, Stat } from '@anime-hub/ui';
import { useState } from 'react';
import { usePercent } from '../../shared/format';
import { Tiles } from '../../shared/Tiles';
import { type EvaluationScope, useEvaluate } from './hooks';
import styles from './Recs.module.css';

/** Порядок строк: простые правила, потом варианты модели (число соседей, примесь популярности), потом порядок подбора целиком. Название модели и пояснение — из i18n по ключу, который отдаёт API. */
const KEYS = ['random', 'popularity', 'quality', 'interest_k10', 'interest', 'interest_pop30', 'full', 'full_k20', 'full_pop45', 'full_genres_x1', 'full_genres_x15', 'full_genres_x3', 'full_levels_half', 'full_no_levels', 'full_no_families', 'full_family_035', 'full_k10', 'full_k5', 'full_pop15', 'co_watch', 'full_co30', 'full_co60', 'full_co100'] as const;

/** Режимы оценки: действующий словарь на всём каталоге либо два словаря на одной выборке пилота (тайтлы, размеченные v3). */
const SCOPES: Record<string, EvaluationScope> = { v2: { vocab: 'v2' }, 'v2-sample': { vocab: 'v2', onlyTaggedIn: 'v3' }, 'v3-sample': { vocab: 'v3', onlyTaggedIn: 'v3' } };

/**
 * Офлайн-оценка подбора: каждая франшиза вашей истории по очереди убирается, модель пересчитывается по остальным, и смотрим, на каком месте среди каталога оказалась убранная.
 * Рядом простые правила, чтобы видеть, что модель даёт сверх них; редкие, средние и популярные тайтлы — отдельно, чтобы выигрыш не был только на хитах.
 */
export function RecsScreen() {
  const { t, i18n } = useTranslation('admin');
  const { number } = useFormat();
  const percent = usePercent();
  const run = useEvaluate();
  const [scope, setScope] = useState('v2');
  const e = run.data;
  const dec = new Intl.NumberFormat(i18n.language, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  const half = (v: number | null | undefined) => (v == null ? '—' : dec.format(v));
  const models = e ? KEYS.flatMap((k) => e.models.find((m) => m.key === k) ?? []) : [];
  return (
    <Panel title={t('recs.title')} aside={t('recs.aside')} flow>
      <p className={styles.hint}>{t('recs.how')}</p>
      <div className={styles.controls}>
        <Select
          label={t('recs.scope.label')}
          options={Object.keys(SCOPES).map((k) => ({ value: k, label: t(`recs.scope.${k}`) }))}
          value={scope}
          onValueChange={setScope}
        />
        <Button loading={run.isPending} onClick={() => run.mutate(SCOPES[scope] ?? SCOPES.v2!)}>{e ? t('recs.rerun') : t('recs.run')}</Button>
      </div>
      {run.isPending && <SkeletonTiles count={4} compact aria-label={t('common.loading')} />}
      {run.isError && <p className={styles.error} role="alert">{t('recs.failed')}</p>}
      {e && e.folds === 0 && <p className={styles.hint} role="status">{t('recs.tooFew', { skipped: e.skipped })}</p>}
      {e && e.folds > 0 && (
        <>
          <Tiles dense>
            <Stat compact label={t('recs.folds')} value={number(e.folds)} hint={e.skipped ? t('recs.skipped', { n: e.skipped }) : undefined} />
            <Stat compact label={t('recs.halves')} value={`${number(e.tune_folds)} / ${number(e.report_folds)}`} hint={t('recs.halvesHint')} />
            <Stat compact label={t('recs.candidates')} value={number(e.candidates)} />
            <Stat compact label={t('recs.lookalikes')} value={number(e.median_lookalikes)} hint={t('recs.lookalikesHint')} />
            <Stat compact label={t('recs.coWatch.covered')} value={`${number(e.co_watch_titles)} / ${number(e.history_titles)}`} hint={t('recs.coWatch.coveredHint')} />
          </Tiles>
          <DataTable
            aria-label={t('recs.title')}
            minWidth={900}
            columns={[
              { key: 'model', label: t('recs.model') },
              { key: 'pct', label: t('recs.percentile') },
              { key: 'halves', label: t('recs.percentileHalves') },
              { key: 'median', label: t('recs.median') },
              { key: 'h10', label: t('recs.hit', { k: 10 }) },
              { key: 'h50', label: t('recs.hit', { k: 50 }) },
              { key: 'h100', label: t('recs.hit', { k: 100 }) },
              { key: 'h50halves', label: t('recs.hit50Halves') },
              ...['rare', 'mid', 'popular'].map((p) => ({ key: p, label: t(`recs.byPopularity.${p}`) })),
            ]}
            rows={models.map((m) => ({
              key: m.key,
              cells: [
                <span key="n" className={m.key === 'full' ? styles.best : undefined}>{t(`recs.models.${m.key}`)}</span>,
                dec.format(m.percentile),
                `${half(m.percentile_tune)} / ${half(m.percentile_report)}`,
                number(Math.round(m.median_rank)),
                percent(m.hit10),
                percent(m.hit50),
                percent(m.hit100),
                `${percent(m.hit50_tune)} / ${percent(m.hit50_report)}`,
                ...m.hit50_by_popularity.map((v) => percent(v)),
              ],
            }))}
          />
          <p className={styles.hint}>{t('recs.reading')}</p>
        </>
      )}
      {e && e.franchises.length > 0 && (
        <>
          <h3 className={styles.sub}>{t('recs.breakdown.title')}</h3>
          <p className={styles.hint}>{t('recs.breakdown.how')}</p>
          <DataTable
            aria-label={t('recs.breakdown.title')}
            minWidth={900}
            columns={[
              { key: 'name', label: t('recs.breakdown.franchise') },
              { key: 'place', label: t('recs.breakdown.place') },
              { key: 'placeInterest', label: t('recs.breakdown.placeInterest') },
              { key: 'placeCoWatch', label: t('recs.breakdown.placeCoWatch') },
              { key: 'twins', label: t('recs.breakdown.lookalikes') },
              { key: 'pop', label: t('recs.breakdown.popularity') },
              { key: 'near', label: t('recs.breakdown.neighbors') },
              { key: 'tags', label: t('recs.breakdown.tags') },
            ]}
            rows={e.franchises.map((f, i) => ({
              key: `${i}-${f.name}`,
              cells: [
                f.name,
                `${number(f.place)} / ${number(f.pool)}`,
                number(f.place_interest),
                number(f.place_co_watch),
                number(f.lookalikes),
                percent(f.popularity),
                f.neighbors.map((n) => `${n.name} (${dec.format(n.similarity)})`).join(', ') || '—',
                <span key="t" className={styles.tags}>
                  {f.tags.length === 0 ? '—' : f.tags.map((tag) => <Badge key={tag.ru} tone={tag.typical ? 'ok' : 'neutral'}>{tag.ru}</Badge>)}
                </span>,
              ],
            }))}
          />
        </>
      )}
    </Panel>
  );
}
