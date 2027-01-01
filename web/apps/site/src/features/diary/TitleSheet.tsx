import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { type CSSProperties, useState } from 'react';
import { ShareTitle, TitleFriends } from '../friends';
import { CatalogPreview } from './CatalogPreview';
import { EntryNote } from './EntryNote';
import { EntryPanel } from './EntryPanel';
import { FranchiseNav } from './FranchiseNav';
import { TitleSheetSkeleton } from './SheetSkeleton';
import { ReadNext } from './ReadNext';
import { SourcePicker } from './SourcePicker';
import { WatchLinkSection } from './WatchLink';
import { FranchiseBlock } from './FranchiseBlock';
import { UpcomingEpisodes } from './UpcomingEpisodes';
import { useEntry, useEntryPreview, useFranchise, useRemoveEntry, useTitleCard } from './hooks';
import type { Entry } from './model';
import { TitleCover } from './TitleCover';
import { FactTiles, TitleMarkup } from './TitleFacts';
import { OpenPageLink } from './OpenPageLink';
import { useOpenTitle } from './useOpenTitle';
import styles from './TitleSheet.module.css';

/** Порядок появления блоков при открытии шторки: каждый следующий на 15 мс позже предыдущего. */
const at = (i: number): { style: CSSProperties } => ({ style: { '--i': i } as CSSProperties });

/**
 * Содержимое шторки карточки тайтла (вид как в демо): обложка с названием поверх, панель записи (статус, серии, оценка — `EntryPanel`), источники, франшиза и «Убрать из дневника».
 * Все значения уходят в API абсолютным числом. При переходе на другой тайтл франшизы обложка сменяется «шторкой» справа налево.
 */
export function TitleSheetBody({ entry: saved }: { entry: Entry }) {
  const { t } = useTranslation('site');
  const preview = useEntryPreview();
  const { entry, saving } = preview(saved);
  const remove = useRemoveEntry();
  const { close, openTitle } = useOpenTitle();
  const franchise = useFranchise(entry.title.franchise_id);
  const card = useTitleCard(entry.title.id);
  const id = entry.title.id;
  // у манги один источник, а друзья видят пока только аниме
  const manga = entry.title.manga != null;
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
        <OpenPageLink title={entry.title} />
        <UpcomingEpisodes items={card.data?.title.upcoming ?? []} />
      </div>
      {card.data && <div {...at(1)}><FactTiles card={card.data} /></div>}
      <EntryPanel entry={entry} saving={saving} {...at(2)} />
      <div {...at(3)}><EntryNote key={id} id={id} saved={saved.note ?? ''} /></div>
      <WatchLinkSection name={entry.title.name} titleId={id} media={manga ? 'manga' : 'anime'} {...at(3)} />
      {card.data && <ReadNext key={`next${id}`} card={card.data} onOpen={openTitle} {...at(4)} />}
      {card.data && <TitleMarkup card={card.data} {...at(4)} />}
      {!manga && (
        <section {...at(5)}>
          <h4>{t('diary.sheet.sources')}</h4>
          {sources && <p className={styles.src}>{sources}</p>}
          <SourcePicker titleId={id} chosen={card.data?.title.chosen_source ?? null} />
        </section>
      )}
      <FranchiseBlock id={entry.title.franchise_id} currentId={id} {...at(6)} />
      <TitleFriends titleId={id} {...at(7)} />
      <ShareTitle titleId={id} {...at(8)} />
      <Button variant="linkDanger" className={styles.remove} loading={remove.isPending} onClick={() => remove.mutate(id, { onSuccess: close })} {...at(9)}>{t('diary.sheet.remove')}</Button>
    </div>
  );
}

/** Загружает запись по id; пока её нет (или тайтла нет в дневнике) — короткое сообщение вместо тела. */
export function TitleSheetContent({ id }: { id: number }) {
  const entry = useEntry(id);
  if (entry.isPending) return <TitleSheetSkeleton />;
  // тайтла нет в дневнике (запись не найдена): показываем его карточку из каталога
  if (entry.isError) return <CatalogPreview id={id} />;
  return <TitleSheetBody entry={entry.data} />;
}
