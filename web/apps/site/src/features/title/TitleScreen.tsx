import { useTranslation } from '@anime-hub/i18n';
import { EmptyState } from '@anime-hub/ui';
import { useEffect } from 'react';
import { useLocation, useNavigate } from 'react-router';
import { titlePath, useTitleCard } from '../diary';
import { mediaOf } from '../media';
import { useViewer } from '../session';
import { TitleAbout } from './TitleAbout';
import { TitleHero } from './TitleHero';
import { TitleSkeleton } from './TitleSkeleton';
import { FranchiseRail, SimilarRail } from './TitleRails';
import styles from './TitleScreen.module.css';

/**
 * Заголовок вкладки по тайтлу; при уходе со страницы — название сайта. Заголовок, с которым страница пришла с сервера, подробнее (вид, число серий), и его
 * же видит поисковик, поэтому он остаётся.
 */
function useDocumentTitle(name: string | undefined, text: string, site: string) {
  useEffect(() => {
    if (!name) return;
    if (!document.title.startsWith(name)) document.title = text;
    return () => { document.title = site; };
  }, [name, text, site]);
}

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
  const navigate = useNavigate();
  const location = useLocation();
  const title = card.data?.title;
  const canonical = title ? titlePath(title.id, title.slug, mediaOf(title)) : null;
  useEffect(() => {
    if (canonical && location.pathname !== canonical) navigate({ pathname: canonical, search: location.search }, { replace: true });
  }, [canonical, location.pathname, location.search, navigate]);
  useDocumentTitle(title?.name, title ? t('titlePage.docTitle', { name: title.name, year: title.year ?? '' }).trim() : '', t('title'));

  if (card.isError) return <EmptyState title={t('titlePage.notFound.title')}>{t('titlePage.notFound.hint')}</EmptyState>;
  if (!card.data) return <TitleSkeleton />;
  return (
    <article className={styles.page}>
      <TitleHero card={card.data} guest={guest} />
      <TitleAbout card={card.data} guest={guest} />
      {card.data.title.franchise_id != null && <FranchiseRail franchiseId={card.data.title.franchise_id} currentId={id} guest={guest} />}
      <SimilarRail id={id} guest={guest} media={mediaOf(card.data.title)} />
    </article>
  );
}
