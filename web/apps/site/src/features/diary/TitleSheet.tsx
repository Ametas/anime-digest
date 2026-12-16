import { useTranslation } from '@anime-hub/i18n';
import { Button, EpisodePicker, Progress, Segmented, SkeletonRows } from '@anime-hub/ui';
import { type CSSProperties, useState } from 'react';
import { TitleFriends } from '../friends';
import { CatalogPreview } from './CatalogPreview';
import { FranchiseNav } from './FranchiseNav';
import { SourcePicker } from './SourcePicker';
import { WatchLinkSection } from './WatchLink';
import { FranchiseBlock } from './FranchiseBlock';
import { UpcomingEpisodes } from './UpcomingEpisodes';
import { useEntry, useEntryPreview, useFranchise, usePatchEntry, useRemoveEntry, useTitleCard } from './hooks';
import { type Entry, maxProgress, percent, shownEpisodes, STATUSES, type Status } from './model';
import { TitleCover } from './TitleCover';
import { TitleFacts } from './TitleFacts';
import { useOpenTitle } from './useOpenTitle';
import styles from './TitleSheet.module.css';

const RATINGS = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '10'] as const;

/** Порядок появления блоков при открытии шторки: каждый следующий на 15 мс позже предыдущего. */
const at = (i: number): { style: CSSProperties } => ({ style: { '--i': i } as CSSProperties });

/**
 * Содержимое шторки карточки тайтла (вид как в демо): обложка с названием поверх, статус, прогресс, оценка, источники, франшиза и «Убрать из дневника».
 * Все значения уходят в API абсолютным числом. При переходе на другой тайтл франшизы обложка сменяется «шторкой» справа налево.
 */
export function TitleSheetBody({ entry: saved }: { entry: Entry }) {
  const { t } = useTranslation('site');
  const preview = useEntryPreview();
  const { entry, saving } = preview(saved);
  const patch = usePatchEntry(saved.title.id);
  const remove = useRemoveEntry();
  const { close } = useOpenTitle();
  const franchise = useFranchise(entry.title.franchise_id);
  const card = useTitleCard(entry.title.id);
  const id = entry.title.id;
  const max = maxProgress(entry);
  const total = entry.title.episodes_total;
  const set = (body: { progress?: number; rating?: number; status?: Status }) => patch.mutate({ titleId: id, body });
  const sources = entry.title.sources.map((s) => s.name).join(' · ');
  // смена обложки заметна, только когда тайтл поменялся под открытой шторкой, а не при первом показе
  const [shownId, setShownId] = useState(id);
  const [swapped, setSwapped] = useState(false);
  if (shownId !== id) {
    setShownId(id);
    setSwapped(true);
  }
  const orig = entry.title.name_orig && entry.title.name_orig !== entry.title.name ? entry.title.name_orig : null;
  return (
    <div className={styles.sheet}>
      <div {...at(0)} className={styles.aside}>
        <div key={id} className={swapped ? `${styles.hero} ${styles.swap}` : styles.hero}>
          <TitleCover fill title={entry.title} className={styles.heroCover} />
          {franchise.data && <FranchiseNav members={franchise.data.titles} currentId={id} />}
          <div className={styles.heroBot} aria-hidden="true">
            <span className={styles.heroTitle}>{entry.title.name}</span>
            {orig && <span className={styles.heroOrig}>{orig}</span>}
          </div>
        </div>
        <UpcomingEpisodes items={card.data?.title.upcoming ?? []} />
      </div>
      {card.data && <TitleFacts card={card.data} {...at(1)} />}
      <section {...at(1)}>
        <h4>{t('diary.sheet.status')}</h4>
        <Segmented variant="pills" aria-label={t('diary.sheet.status')} value={entry.status} onValueChange={(status) => set({ status })} options={STATUSES.map((s) => ({ value: s, label: t(`diary.status.${s}`) }))} />
      </section>
      <section {...at(2)}>
        <h4>{t('diary.sheet.progress')}</h4>
        <div className={styles.step}>
          <Button radial className={styles.round} aria-label={t('diary.episodes.minus', { name: entry.title.name })} disabled={entry.progress <= 0 || saving} onClick={() => patch.step(entry, -1)}>−</Button>
          <b>{total == null ? entry.progress : t('diary.sheet.ratio', { current: entry.progress, total })}</b>
          <Button radial className={styles.round} aria-label={t('diary.episodes.plus', { name: entry.title.name })} disabled={entry.progress >= max || saving} onClick={() => patch.step(entry, 1)}>+</Button>
        </div>
        <Progress value={percent(entry)} aria-label={t('diary.progressOf', { name: entry.title.name })} />
        <div className={styles.pick}><EpisodePicker
          value={entry.progress}
          max={shownEpisodes(entry)}
          available={max}
          disabled={saving}
          onValueChange={(progress) => set({ progress })}
          labels={{ zero: t('diary.sheet.pick.zero'), last: max < shownEpisodes(entry) ? t('diary.sheet.pick.lastAired') : t('diary.sheet.pick.last'), group: t('diary.sheet.pick.group'), slider: t('diary.sheet.pick.slider'), minus10: t('diary.sheet.pick.minus10'), plus10: t('diary.sheet.pick.plus10'), episode: (n) => t('diary.sheet.pick.episode', { name: entry.title.name, n }), unaired: (n) => t('diary.sheet.pick.unaired', { name: entry.title.name, n }) }}
        />
        </div>
        <p className={styles.pc}>{t('diary.sheet.watched', { percent: percent(entry) })}</p>
      </section>
      <section {...at(3)}>
        <h4>{t('diary.sheet.rating')}</h4>
        <Segmented variant="pills" aria-label={t('diary.sheet.ratingLabel')} value={entry.rating ? String(entry.rating) : ''} onValueChange={(v) => set({ rating: Number(v) })} options={RATINGS.map((r) => ({ value: r, label: r }))} />
      </section>
      <WatchLinkSection titleId={id} {...at(4)} />
      <section {...at(5)}>
        <h4>{t('diary.sheet.sources')}</h4>
        {sources && <p className={styles.src}>{sources}</p>}
        <SourcePicker titleId={id} chosen={card.data?.title.chosen_source ?? null} />
      </section>
      <FranchiseBlock id={entry.title.franchise_id} currentId={id} {...at(6)} />
      <TitleFriends titleId={id} {...at(7)} />
      <Button variant="linkDanger" className={styles.remove} loading={remove.isPending} onClick={() => remove.mutate(id, { onSuccess: close })} {...at(8)}>{t('diary.sheet.remove')}</Button>
    </div>
  );
}

/** Загружает запись по id; пока её нет (или тайтла нет в дневнике) — короткое сообщение вместо тела. */
export function TitleSheetContent({ id }: { id: number }) {
  const { t } = useTranslation('site');
  const entry = useEntry(id);
  if (entry.isPending) return <SkeletonRows rows={5} aria-label={t('diary.loading')} />;
  // тайтла нет в дневнике (запись не найдена): показываем его карточку из каталога
  if (entry.isError) return <CatalogPreview id={id} />;
  return <TitleSheetBody entry={entry.data} />;
}
