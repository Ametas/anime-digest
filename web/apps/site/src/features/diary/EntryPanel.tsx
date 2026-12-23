import { useTranslation } from '@anime-hub/i18n';
import { Button, EpisodePicker, Progress, Segmented } from '@anime-hub/ui';
import { type CSSProperties, useState } from 'react';
import { MascotSign } from '../look';
import { EntryStepper } from './EntryStepper';
import { usePatchEntry } from './hooks';
import { type Entry, maxProgress, percent, shownEpisodes, STATUSES, type Status } from './model';
import styles from './EntryPanel.module.css';

const RATINGS = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '10'] as const;

/**
 * Запись дневника в шторке одной плотной панелью: статус капсулой на всю ширину, серии кнопками ±1, тонкая полоса прогресса и ряд оценок.
 * Тайтл пришёл по совету маскота — внизу его подпись. Быстрый выбор серии раскрывается по нажатию на «N / M». Все значения уходят в API абсолютным числом.
 */
export function EntryPanel({ entry, saving, style }: { entry: Entry; saving: boolean; style?: CSSProperties }) {
  const { t } = useTranslation('site');
  const patch = usePatchEntry(entry.title.id);
  const [picking, setPicking] = useState(false);
  const id = entry.title.id;
  const name = entry.title.name;
  const max = maxProgress(entry);
  const total = entry.title.episodes_total;
  const set = (body: { progress?: number; rating?: number; status?: Status }) => patch.mutate({ titleId: id, body });
  const pickerId = `episodes-${id}`;
  const ratio = total == null ? String(entry.progress) : t('diary.sheet.ratio', { current: entry.progress, total });
  return (
    <section className={styles.panel} style={style} aria-label={t('diary.sheet.panel')}>
      <Segmented block size="sm" aria-label={t('diary.sheet.status')} value={entry.status} onValueChange={(status) => set({ status })} options={STATUSES.map((s) => ({ value: s, label: t(`diary.status.${s}`) }))} />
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
            onValueChange={(progress) => set({ progress })}
            labels={{ zero: t('diary.sheet.pick.zero'), last: max < shownEpisodes(entry) ? t('diary.sheet.pick.lastAired') : t('diary.sheet.pick.last'), group: t('diary.sheet.pick.group'), slider: t('diary.sheet.pick.slider'), minus10: t('diary.sheet.pick.minus10'), plus10: t('diary.sheet.pick.plus10'), episode: (n) => t('diary.sheet.pick.episode', { name, n }), unaired: (n) => t('diary.sheet.pick.unaired', { name, n }) }}
          />
        </div>
      )}
      <div className={styles.row}>
        <span className={styles.label}>{t('diary.sheet.rating')}</span>
        <Segmented variant="pills" size="sm" aria-label={t('diary.sheet.ratingLabel')} value={entry.rating ? String(entry.rating) : ''} onValueChange={(v) => set({ rating: Number(v) })} options={RATINGS.map((r) => ({ value: r, label: r }))} />
      </div>
      {entry.advised_by && <MascotSign id={entry.advised_by} compact advised />}
    </section>
  );
}
