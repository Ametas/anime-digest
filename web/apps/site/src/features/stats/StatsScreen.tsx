import { useTranslation } from '@anime-hub/i18n';
import { Bars, Panel, Segmented, Stat } from '@anime-hub/ui';
import { type Period, PERIODS, useStats } from './hooks';
import { monthDate, splitMinutes } from './model';
import { useState } from 'react';
import styles from './StatsScreen.module.css';

const STATUS_ORDER = ['watching', 'completed', 'planned', 'on_hold', 'dropped'] as const;

/** Экран статистики: плитки, статусы, жанры, оценки и динамика по месяцам. Все числа считает API; «время» всегда оценка, и экран это говорит. */
export function StatsScreen() {
  const { t, i18n } = useTranslation('site');
  const [period, setPeriod] = useState<Period>('all');
  const stats = useStats(period);
  const number = new Intl.NumberFormat(i18n.language);
  const month = new Intl.DateTimeFormat(i18n.language, { month: 'short', year: '2-digit', timeZone: 'UTC' });
  if (stats.isPending) return <p role="status">{t('stats.loading')}</p>;
  if (stats.isError) return <p role="alert">{t('stats.error')}</p>;
  const s = stats.data;
  const time = splitMinutes(s.minutes);
  return (
    <div className={styles.screen}>
      <Segmented aria-label={t('stats.period.label')} value={period} onValueChange={setPeriod} options={PERIODS.map((p) => ({ value: p, label: t(`stats.period.${p}`) }))} />
      <div className={styles.tiles}>
        <Stat label={t('stats.titles')} value={number.format(s.total)} />
        <Stat label={t('stats.episodes')} value={number.format(s.episodes)} />
        <Stat label={t('stats.time')} value={t('stats.timeValue', time)} hint={s.minutes_is_estimate ? t('stats.estimate') : undefined} />
        <Stat label={t('stats.avgRating')} value={s.avg_rating == null ? '—' : number.format(Math.round(s.avg_rating * 10) / 10)} />
      </div>
      <div className={styles.panels}>
        <Panel title={t('stats.byStatus')}>
          <Bars aria-label={t('stats.byStatus')} items={STATUS_ORDER.map((k) => ({ key: k, label: t(`diary.status.${k}`), value: s.by_status[k] }))} />
        </Panel>
        <Panel title={t('stats.genres')}>
          {s.top_genres.length === 0 ? <p className={styles.empty}>{t('stats.noGenres')}</p> : (
            <Bars aria-label={t('stats.genres')} items={s.top_genres.map((g) => ({ key: String(g.id), label: g.name, value: g.count }))} />
          )}
        </Panel>
        <Panel title={t('stats.ratings')}>
          <Bars aria-label={t('stats.ratings')} items={s.rating_distribution.map((count, i) => ({ key: String(i + 1), label: String(i + 1), value: count }))} />
        </Panel>
        <Panel title={t('stats.dynamics')} aside={t('stats.dynamicsHint')}>
          <Bars aria-label={t('stats.dynamics')} items={s.by_month.map((m) => ({ key: m.month, label: month.format(monthDate(m.month)), value: m.episodes, valueLabel: t('stats.monthValue', { episodes: m.episodes, completed: m.completed }) }))} />
        </Panel>
      </div>
    </div>
  );
}
