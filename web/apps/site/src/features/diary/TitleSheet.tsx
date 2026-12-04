import { useTranslation } from '@anime-hub/i18n';
import { Button, Progress, Segmented } from '@anime-hub/ui';
import { FranchiseMembers } from './FranchiseMembers';
import { useEntry, useFranchise, usePatchEntry, useRemoveEntry } from './hooks';
import { type Entry, maxProgress, percent, STATUSES, type Status } from './model';
import { TitleCover } from './TitleCover';
import { useOpenTitle } from './useOpenTitle';
import styles from './TitleSheet.module.css';

const RATINGS = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '10'] as const;

/** Содержимое шторки карточки тайтла: статус, прогресс, оценка, источники, франшиза и «Убрать из дневника». Все значения уходят в API абсолютными числами. */
export function TitleSheetBody({ entry }: { entry: Entry }) {
  const { t } = useTranslation('site');
  const patch = usePatchEntry();
  const remove = useRemoveEntry();
  const { close } = useOpenTitle();
  const franchise = useFranchise(entry.title.franchise_id);
  const id = entry.title.id;
  const max = maxProgress(entry);
  const total = entry.title.episodes_total;
  const set = (body: { progress?: number; rating?: number; status?: Status }) => patch.mutate({ titleId: id, body });
  const sources = entry.title.sources.map((s) => s.name).join(' · ');
  return (
    <div className={styles.sheet}>
      <div className={styles.hero}><TitleCover title={entry.title} /></div>
      <section>
        <h4>{t('diary.sheet.status')}</h4>
        <Segmented aria-label={t('diary.sheet.status')} value={entry.status} onValueChange={(status) => set({ status })} options={STATUSES.map((s) => ({ value: s, label: t(`diary.status.${s}`) }))} />
      </section>
      <section>
        <h4>{t('diary.sheet.progress')}</h4>
        <div className={styles.step}>
          <Button size="sm" aria-label={t('diary.episodes.minus', { name: entry.title.name })} disabled={entry.progress <= 0 || patch.isPending} onClick={() => set({ progress: entry.progress - 1 })}>−</Button>
          <b>{total == null ? entry.progress : t('diary.episodes.of', { current: entry.progress, total })}</b>
          <Button size="sm" aria-label={t('diary.episodes.plus', { name: entry.title.name })} disabled={entry.progress >= max || patch.isPending} onClick={() => set({ progress: entry.progress + 1 })}>+</Button>
        </div>
        <Progress value={percent(entry)} aria-label={t('diary.progressOf', { name: entry.title.name })} />
        <p className={styles.pc}>{t('diary.sheet.watched', { percent: percent(entry) })}</p>
      </section>
      <section>
        <h4>{t('diary.sheet.rating')}</h4>
        <Segmented aria-label={t('diary.sheet.ratingLabel')} value={entry.rating ? String(entry.rating) : ''} onValueChange={(v) => set({ rating: Number(v) })} options={RATINGS.map((r) => ({ value: r, label: r }))} />
      </section>
      {sources && <section><h4>{t('diary.sheet.sources')}</h4><p className={styles.src}>{sources}</p></section>}
      {franchise.data && franchise.data.titles.length > 1 && (
        <section>
          <h4>{t('diary.sheet.franchise', { name: franchise.data.name })}</h4>
          <FranchiseMembers members={franchise.data.titles} currentId={id} />
        </section>
      )}
      <Button variant="danger" size="sm" loading={remove.isPending} onClick={() => remove.mutate(id, { onSuccess: close })}>{t('diary.sheet.remove')}</Button>
    </div>
  );
}

/** Загружает запись по id; пока её нет (или тайтла нет в дневнике) — короткое сообщение вместо тела. */
export function TitleSheetContent({ id }: { id: number }) {
  const { t } = useTranslation('site');
  const entry = useEntry(id);
  if (entry.isPending) return <p role="status">{t('diary.loading')}</p>;
  if (entry.isError) return <p role="alert">{t('diary.error')}</p>;
  return <TitleSheetBody entry={entry.data} />;
}
