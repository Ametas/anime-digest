import { useTranslation } from '@anime-hub/i18n';
import type { components } from '@anime-hub/api/site';
import { Button, SkeletonGroup } from '@anime-hub/ui';
import { Link } from 'react-router';
import { EntryPanel, FactTiles, TitleCover, useEntry, useEntryPreview, useOpenTitle } from '../diary';
import { catalogPath } from '../catalog/paths';
import { useAddToDiary } from '../search';
import { mediaOf, withMedia } from '../media';
import { LOGIN_PAGE } from '../session';
import styles from './TitleScreen.module.css';
import { EntryPanelSkeleton } from './TitleSkeleton';

type Card = components['schemas']['TitleCard'];

/** Запись дневника по тайтлу: компактная панель (статус, серии, оценка) или «Добавить в дневник», если записи нет. */
function DiaryActions({ id }: { id: number }) {
  const { t } = useTranslation('site');
  const entry = useEntry(id);
  const preview = useEntryPreview();
  const add = useAddToDiary();
  if (entry.isPending) return <SkeletonGroup aria-label={t('diary.loading')}><EntryPanelSkeleton /></SkeletonGroup>;
  if (entry.isError) {
    return (
      <div className={styles.add}>
        <Button variant="fill" loading={add.isPending} onClick={() => add.mutate({ kind: 'title', id })}>{t('diary.preview.add')}</Button>
        {add.isError && <p role="alert">{t('diary.error')}</p>}
      </div>
    );
  }
  const { entry: shown, saving } = preview(entry.data);
  return <EntryPanel entry={shown} saving={saving} />;
}

/** У гостя вместо записи дневника — вход: дневник, оценки и подбор только с аккаунтом. */
function GuestActions() {
  const { t } = useTranslation('site');
  return (
    <div className={styles.add}>
      <Button variant="fill" onClick={() => window.location.assign(LOGIN_PAGE)}>{t('guest.addToDiary')}</Button>
      <span className={styles.hint}>{t('guest.why')}</span>
    </div>
  );
}

/** Верх страницы тайтла: хлебные крошки, обложка, название и оригинал, плитки фактов и запись дневника (у гостя — вход). */
export function TitleHero({ card, guest }: { card: Card; guest: boolean }) {
  const { t } = useTranslation('site');
  const { openFranchise } = useOpenTitle();
  const { title } = card;
  const kind = title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null;
  return (
    <header className={styles.hero}>
      <nav aria-label={t('titlePage.crumbs')}>
        <ol className={styles.crumbs}>
          <li>
            {guest
              ? <Link to={catalogPath(mediaOf(title))}>{t(`catalog.root.${mediaOf(title)}`)}</Link>
              : <Link to={withMedia('/search', mediaOf(title))}>{t('nav.search')}</Link>}
          </li>
          {title.franchise_id != null && !guest && (
            <li><Button variant="link" size="sm" onClick={() => openFranchise(title.franchise_id!)}>{t('titlePage.franchiseCrumb')}</Button></li>
          )}
          <li aria-current="page">{kind ?? title.name}</li>
        </ol>
      </nav>
      <div className={styles.top}>
        <div className={styles.poster}><TitleCover fill title={title} bare /></div>
        <div className={styles.info}>
          <div className={styles.names}>
            <h1 className={styles.h1}>{title.name}</h1>
            {title.name_orig !== title.name && <p className={styles.alt}>{title.name_orig}</p>}
          </div>
          <FactTiles card={card} />
          {guest ? <GuestActions /> : <DiaryActions id={title.id} />}
        </div>
      </div>
    </header>
  );
}
