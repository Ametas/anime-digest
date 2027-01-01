import { useTranslation } from '@anime-hub/i18n';
import { titlePath, useTitleCard } from '../diary';
import { mediaOf } from '../media';
import { useViewer } from '../session';
import { CharactersRail } from './CharactersRail';
import { PageError } from './PageError';
import { TitleAbout } from './TitleAbout';
import { TitleHero } from './TitleHero';
import { TitleSkeleton } from './TitleSkeleton';
import { FranchiseRail, SimilarRail } from './TitleRails';
import { useCanonicalPath } from './useCanonicalPath';
import { useDocumentTitle } from './useDocumentTitle';
import styles from './TitleScreen.module.css';

/**
 * Страница тайтла `/anime/{id}-{slug}` (у манги `/manga/…`): всё, что знает каталог, и запись дневника. Тайтл ищется по id; адрес с другим словом
 * заменяется каноническим (без новой записи в истории). Разметка — по прототипу страницы тайтла.
 */
export function TitleScreen({ id }: { id: number }) {
  // гость (без входа) видит каталог из публичных ручек: без дневника, друзей и шторок; пока не ясно, кто смотрит, ничего не запрашиваем
  const viewer = useViewer();
  if (viewer === 'pending') return <TitleSkeleton />;
  return <TitleView id={id} guest={viewer === 'guest'} />;
}

function TitleView({ id, guest }: { id: number; guest: boolean }) {
  const { t } = useTranslation('site');
  const card = useTitleCard(id, guest);
  const title = card.data?.title;
  useCanonicalPath(title ? titlePath(title.id, title.slug, mediaOf(title)) : null);
  useDocumentTitle(title?.name, title ? t('titlePage.docTitle', { name: title.name, year: title.year ?? '' }).trim() : '', t('title'));

  if (card.isError) return <PageError error={card.error} missing={{ title: t('titlePage.notFound.title'), hint: t('titlePage.notFound.hint') }} onRetry={() => void card.refetch()} />;
  if (!card.data) return <TitleSkeleton />;
  return (
    <article className={styles.page}>
      <TitleHero card={card.data} guest={guest} />
      <TitleAbout card={card.data} guest={guest} />
      {mediaOf(card.data.title) === 'anime' && <CharactersRail titleId={id} />}
      {card.data.title.franchise_id != null && <FranchiseRail franchiseId={card.data.title.franchise_id} currentId={id} guest={guest} />}
      <SimilarRail id={id} guest={guest} media={mediaOf(card.data.title)} />
    </article>
  );
}
