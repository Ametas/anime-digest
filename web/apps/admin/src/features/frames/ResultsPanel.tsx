import { useFormat, useTranslation } from '@anime-hub/i18n';
import { DataTable, Panel } from '@anime-hub/ui';
import { usePercent } from '../../shared/format';
import type { FrameTest } from './hooks';
import styles from './Frames.module.css';

/** Насколько модели совпали с владельцем. Рядом — сколько удачных дал бы случайный выбор: без этого числа доля ни о чём не говорит. */
export function ResultsPanel({ test }: { test: FrameTest }) {
  const { t } = useTranslation('admin');
  const { number } = useFormat();
  const percent = usePercent();
  if (test.models.length === 0) return null;
  const share = (part: number, whole: number) => (whole > 0 ? percent(part / whole) : '—');
  return (
    <Panel title={t('frames.results.title')} aside={t('frames.results.chance', { share: percent(test.chance) })} flow>
      <DataTable
        aria-label={t('frames.results.title')}
        minWidth={820}
        columns={[
          { key: 'model', label: t('frames.results.model') },
          { key: 'done', label: t('frames.results.done'), numeric: true },
          { key: 'good', label: t('frames.results.good'), numeric: true },
          { key: 'bad', label: t('frames.results.bad'), numeric: true },
          { key: 'never', label: t('frames.results.never'), numeric: true },
          { key: 'caught', label: t('frames.results.caught'), numeric: true },
          { key: 'rejected', label: t('frames.results.rejected'), numeric: true },
          { key: 'steady', label: t('frames.results.steady'), numeric: true },
          { key: 'time', label: t('frames.results.time'), numeric: true },
        ]}
        rows={test.models.map((m) => ({
          key: m.model,
          cells: [
            m.model,
            t('frames.results.of', { part: number(m.done), whole: number(m.total) }),
            share(m.good, m.picks),
            share(m.bad, m.picks),
            number(m.never),
            m.never_shown > 0 ? t('frames.results.of', { part: number(m.never_caught), whole: number(m.never_shown) }) : '—',
            number(m.good_rejected),
            m.steady == null ? '—' : percent(m.steady),
            m.avg_latency_ms == null ? '—' : t('frames.results.seconds', { count: Math.round(m.avg_latency_ms / 1000) }),
          ],
        }))}
      />
      <p className={styles.hint}>{t('frames.results.hint')}</p>
      {test.models.filter((m) => m.errors.length > 0).map((m) => (
        <p key={m.model} className={styles.fail}>{t('frames.results.errors', { model: m.model, detail: m.errors.join('; ') })}</p>
      ))}
    </Panel>
  );
}
