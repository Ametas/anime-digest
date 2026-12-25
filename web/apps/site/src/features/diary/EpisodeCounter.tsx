import { useTranslation } from '@anime-hub/i18n';
import { Button, EpisodePicker, Progress } from '@anime-hub/ui';
import { useState } from 'react';
import { EntryStepper } from './EntryStepper';
import { type Entry, maxProgress, percent, shownEpisodes } from './model';
import styles from './EntryPanel.module.css';

/** Серии записи: кнопки ±1, доля просмотренного и тонкая полоса. Быстрый выбор серии раскрывается по нажатию на «N / M». */
export function EpisodeCounter({ entry, saving, onChange }: { entry: Entry; saving: boolean; onChange: (progress: number) => void }) {
  const { t } = useTranslation('site');
  const [picking, setPicking] = useState(false);
  const name = entry.title.name;
  const max = maxProgress(entry);
  const total = entry.title.episodes_total;
  const pickerId = `episodes-${entry.title.id}`;
  const ratio = total == null ? String(entry.progress) : t('diary.sheet.ratio', { current: entry.progress, total });
  return (
    <>
      <div className={styles.row}>
        <span className={styles.label}>{t('diary.sheet.episodes')}</span>
        <div className={styles.step}>
          <EntryStepper compact variant="ghost" entry={entry} saving={saving} middle={
            <Button size="sm" variant="ghost" className={styles.count} aria-expanded={picking} aria-controls={pickerId} aria-label={t('diary.sheet.pickOpen', { ratio })} onClick={() => setPicking((v) => !v)}>{ratio}</Button>
          } />
        </div>
        <span className={styles.pc}>{t('diary.sheet.watched', { percent: percent(entry) })}</span>
      </div>
      <Progress className={styles.bar} value={percent(entry)} aria-label={t('diary.progressOf', { name })} />
      {picking && (
        <div id={pickerId}>
          <EpisodePicker
            value={entry.progress}
            max={shownEpisodes(entry)}
            available={max}
            disabled={saving}
            onValueChange={onChange}
            labels={{ zero: t('diary.sheet.pick.zero'), last: max < shownEpisodes(entry) ? t('diary.sheet.pick.lastAired') : t('diary.sheet.pick.last'), group: t('diary.sheet.pick.group'), slider: t('diary.sheet.pick.slider'), minus10: t('diary.sheet.pick.minus10'), plus10: t('diary.sheet.pick.plus10'), episode: (n) => t('diary.sheet.pick.episode', { name, n }), unaired: (n) => t('diary.sheet.pick.unaired', { name, n }) }}
          />
        </div>
      )}
    </>
  );
}
