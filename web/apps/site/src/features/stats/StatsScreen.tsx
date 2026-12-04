import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Bars, Columns, Donut, Panel, Ring, Segmented, Stat } from '@anime-hub/ui';
import { type Period, PERIODS, useStats } from './hooks';
import { splitMinutes } from './model';
import styles from './StatsScreen.module.css';

const STATUS_ORDER = ['watching', 'planned', 'completed', 'on_hold', 'dropped'] as const;

/** Переключатель периода: стоит в шапке экрана справа, состояние держит страница. */
export function StatsPeriodPicker({ value, onChange }: { value: Period; onChange: (period: Period) => void }) {
  const { t } = useTranslation('site');
  return <Segmented aria-label={t('stats.period.label')} value={value} onValueChange={onChange} options={PERIODS.map((p) => ({ value: p, label: t(`stats.period.${p}`) }))} />;
}

/** Экран статистики: главная плитка, кольцо оценки, динамика по месяцам, статусы, жанры, оценки. Все числа считает API; «время» всегда оценка, и экран это говорит. */
export function StatsScreen({ period }: { period: Period }) {
  const { t } = useTranslation('site');
  const stats = useStats(period);
  const { number, monthYear } = useFormat();
  if (stats.isPending) return <p role="status">{t('stats.loading')}</p>;
  if (stats.isError) return <p role="alert">{t('stats.error')}</p>;
  const s = stats.data;
  const time = splitMinutes(s.minutes);
  const rated = s.rating_distribution.reduce((sum, n) => sum + n, 0);
  const avg = s.avg_rating == null ? null : Math.round(s.avg_rating * 10) / 10;
  return (
    <div className={styles.grid}>
      <Stat hero tone="fill" className={styles.episodes} label={t('stats.episodes')} value={number(s.episodes)} hint={`${t('stats.timeValue', time)} · ${t('stats.estimate')}`} />
      <Stat tone="deep" className={styles.titles} label={t('stats.titles')} value={number(s.total)} />
      <Panel tone="deep" className={styles.rating}>
        <div className={styles.ratingBody}>
          {avg == null ? <p className={styles.empty}>{t('stats.noRatings')}</p> : (
            <>
              <Ring value={avg / 10} aria-label={t('stats.avgRatingValue', { value: number(avg) })}>{number(avg)}</Ring>
              <div>
                <b className={styles.ratingLabel}>{t('stats.avgRating')}</b>
                <p className={styles.ratingHint}>{t('stats.ratedOf', { rated, total: s.total })}</p>
              </div>
            </>
          )}
        </div>
      </Panel>
      <Panel tone="fill" className={styles.dynamics} title={t('stats.dynamics')} aside={t('stats.dynamicsHint')}>
        <Columns aria-label={t('stats.dynamics')} highlightLast items={s.by_month.map((m) => ({ key: m.month, label: monthYear(m.month), value: m.episodes }))} />
      </Panel>
      <Panel className={styles.statuses} title={t('stats.byStatus')}>
        <Donut aria-label={t('stats.byStatus')} total={number(s.total)} parts={STATUS_ORDER.map((k) => ({ key: k, label: t(`diary.status.${k}`), value: s.by_status[k] }))} />
      </Panel>
      <Panel tone="deep" className={styles.genres} title={t('stats.genres')}>
        {s.top_genres.length === 0 ? <p className={styles.empty}>{t('stats.noGenres')}</p> : (
          <Bars aria-label={t('stats.genres')} items={s.top_genres.map((g) => ({ key: String(g.id), label: g.name, value: g.count }))} />
        )}
      </Panel>
      <Panel className={styles.ratings} title={t('stats.ratings')} aside={t('stats.ratedCount', { count: rated })}>
        <Columns aria-label={t('stats.ratings')} items={s.rating_distribution.map((count, i) => ({ key: String(i + 1), label: String(i + 1), value: count }))} />
      </Panel>
    </div>
  );
}
