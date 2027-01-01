import { useTranslation } from '@anime-hub/i18n';
import { Button, Progress, Segmented } from '@anime-hub/ui';
import type { CSSProperties } from 'react';
import { MascotSign } from '../look';
import { mediaOf, wordsFor } from '../media';
import { EpisodeCounter } from './EpisodeCounter';
import { useMarkKnownRead, usePatchEntry } from './hooks';
import { type Entry, percent, STATUSES, type Status } from './model';
import { MangaCounter } from './MangaCounter';
import styles from './EntryPanel.module.css';

const RATINGS = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '10'] as const;

/** Первые главы знакомы только по аниме. Можно и прочитать: тогда они войдут в статистику. */
function KnownChapters({ id, count }: { id: number; count: number }) {
  const { t } = useTranslation('site');
  const mark = useMarkKnownRead(id);
  return (
    <div className={styles.row}>
      <span className={styles.known}>{t(count === 1 ? 'diary.known.first' : 'diary.known.text', { last: count })}</span>
      <Button size="sm" loading={mark.isPending} onClick={() => mark.mutate()}>{t('diary.known.read')}</Button>
      {mark.isError && <p role="alert">{t('diary.error')}</p>}
    </div>
  );
}

/**
 * Запись дневника в шторке одной плотной панелью: статус капсулой на всю ширину, серии (`EpisodeCounter`) или главы и тома (`MangaCounter`), ряд оценок.
 * Тайтл пришёл по совету маскота — внизу его подпись. Все значения уходят в API абсолютным числом.
 */
export function EntryPanel({ entry, saving, style }: { entry: Entry; saving: boolean; style?: CSSProperties }) {
  const { t } = useTranslation('site');
  const patch = usePatchEntry(entry.title.id);
  const id = entry.title.id;
  const name = entry.title.name;
  const context = wordsFor(mediaOf(entry.title));
  const set = (body: { progress?: number; progress_volumes?: number; rating?: number; status?: Status }) => patch.mutate({ titleId: id, body });
  return (
    <section className={styles.panel} style={style} aria-label={t('diary.sheet.panel')}>
      <Segmented block size="sm" aria-label={t('diary.sheet.status')} value={entry.status} onValueChange={(status) => set({ status })} options={STATUSES.map((s) => ({ value: s, label: t(`diary.status.${s}`, { context }) }))} />
      {entry.title.manga ? (
        <>
          <MangaCounter key={`c${id}`} entry={entry} saving={saving} counter="progress" onChange={(progress) => set({ progress })} />
          {entry.title.manga.chapters_total != null && <Progress className={styles.bar} value={percent(entry)} aria-label={t('diary.progressOf', { name, context })} />}
          {entry.known_chapters != null && <KnownChapters id={id} count={entry.known_chapters} />}
          <MangaCounter key={`v${id}`} entry={entry} saving={saving} counter="progress_volumes" onChange={(progress_volumes) => set({ progress_volumes })} />
        </>
      ) : (
        <EpisodeCounter entry={entry} saving={saving} onChange={(progress) => set({ progress })} />
      )}
      <div className={styles.row}>
        <span className={styles.label}>{t('diary.sheet.rating')}</span>
        <Segmented variant="pills" size="sm" aria-label={t('diary.sheet.ratingLabel')} value={entry.rating ? String(entry.rating) : ''} onValueChange={(v) => set({ rating: Number(v) })} options={RATINGS.map((r) => ({ value: r, label: r }))} />
      </div>
      {entry.advised_by && <MascotSign id={entry.advised_by} compact as="advised" />}
    </section>
  );
}
