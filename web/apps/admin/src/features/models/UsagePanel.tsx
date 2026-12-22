import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Columns, DataTable, EmptyState, Panel, Segmented, SkeletonTiles, Stat } from '@anime-hub/ui';
import { useState } from 'react';
import { useMoney } from '../../shared/format';
import { Tiles } from '../../shared/Tiles';
import { type LlmSpend, useUsage } from './hooks';
import styles from './Models.module.css';
import { costBuckets, type Grouping, spendRows } from './spend';

const PERIODS = ['7', '30', '90'] as const;
const GROUPS: Grouping[] = ['key', 'model', 'purpose'];
/** Расходы на модели за период: итоги, график по дням и таблица по ключам, моделям или назначению. */
export function UsagePanel() {
  const { t } = useTranslation('admin');
  const { number, compact, dayNumeric } = useFormat();
  const money = useMoney();
  const [period, setPeriod] = useState<(typeof PERIODS)[number]>('30');
  const [by, setBy] = useState<Grouping>('key');
  const q = useUsage(Number(period));
  // без цены расход неизвестен: прочерк, а не ноль
  const cost = (s: LlmSpend) => (s.unpriced > 0 && s.cost === 0 ? money(null) : money(s.cost));
  const total = q.data?.total;
  const chart = costBuckets(q.data?.by_day ?? []);
  return (
    <Panel title={t('llm.usage.title')} aside={t('llm.usage.aside')} flow>
      <div className={styles.switch}><Segmented size="sm" aria-label={t('llm.usage.period')} value={period} onValueChange={setPeriod}
        options={PERIODS.map((value) => ({ value, label: t('llm.usage.days', { count: Number(value) }) }))} /></div>
      {q.isPending && <SkeletonTiles count={4} compact aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('llm.usage.failed')}</p>}
      {total?.requests === 0 && <EmptyState title={t('llm.usage.empty')} />}
      {q.data && total && total.requests > 0 && (
        <>
          <Tiles>
            <Stat compact label={t('llm.usage.cost')} value={cost(total)} />
            <Stat compact label={t('llm.usage.requests')} value={number(total.requests)} hint={total.failures > 0 ? t('llm.usage.failures', { count: total.failures }) : undefined} />
            <Stat compact label={t('llm.usage.input')} value={compact(total.input + total.cache_read + total.cache_write)} hint={t('llm.usage.cached', { value: compact(total.cache_read) })} />
            <Stat compact label={t('llm.usage.output')} value={compact(total.output)} />
          </Tiles>
          {total.cost > 0 && (
            <figure className={styles.chart}>
              <figcaption className={styles.hint}>{t('llm.usage.chart', { count: chart.size })}</figcaption>
              <Columns aria-label={t('llm.usage.chart', { count: chart.size })} highlightLast
                items={chart.items.map((c) => ({ key: c.day, label: dayNumeric(c.day), value: c.cost, valueLabel: c.cost > 0 ? number(Number(c.cost.toFixed(2))) : '' }))} />
            </figure>
          )}
          <div className={styles.switch}><Segmented size="sm" aria-label={t('llm.usage.group')} value={by} onValueChange={setBy}
            options={GROUPS.map((value) => ({ value, label: t(`llm.usage.by.${value}`) }))} /></div>
          <DataTable aria-label={t(`llm.usage.by.${by}`)} minWidth={720}
            columns={[
              { key: 'name', label: t(`llm.usage.column.${by}`) },
              { key: 'requests', label: t('llm.usage.requests'), numeric: true },
              { key: 'input', label: t('llm.usage.input'), numeric: true },
              { key: 'output', label: t('llm.usage.output'), numeric: true },
              { key: 'cost', label: t('llm.usage.cost'), numeric: true },
            ]}
            rows={spendRows(q.data, by).map((r) => {
              const name = by === 'purpose' ? t(`llm.usage.purposes.${r.name}`) : r.name;
              return {
                key: r.key,
                dim: r.nested,
                cells: [
                  <span key="name" className={r.nested ? styles.nested : undefined}>{r.tail ? t('llm.usage.withTail', { name, tail: r.tail }) : name}</span>,
                  number(r.spend.requests),
                  number(r.spend.input + r.spend.cache_read + r.spend.cache_write),
                  number(r.spend.output),
                  cost(r.spend),
                ],
              };
            })} />
          {total.unpriced > 0 && <p className={styles.hint}>{t('llm.usage.unpriced', { count: total.unpriced })}</p>}
        </>
      )}
    </Panel>
  );
}
