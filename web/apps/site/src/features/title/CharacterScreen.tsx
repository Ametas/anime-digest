import { useTranslation } from '@anime-hub/i18n';
import { EmptyState, SkeletonList } from '@anime-hub/ui';
import { CharacterInfo } from './CharacterInfo';
import { characterPath } from './characterPath';
import { useCharacter } from './hooks';
import { useCanonicalPath } from './useCanonicalPath';
import { useDocumentTitle } from './useDocumentTitle';
import styles from './TitleScreen.module.css';

/** Страница персонажа `/character/{id}-{slug}`: то же, что в шторке, со своим адресом. Одна для гостя и вошедшего. */
export function CharacterScreen({ id }: { id: number }) {
  const { t } = useTranslation('site');
  const q = useCharacter(id);
  const c = q.data;
  useCanonicalPath(c ? characterPath(c.id, c.slug) : null);
  useDocumentTitle(c?.name, c ? t('characterPage.docTitle', { name: c.name, title: c.titles[0]?.name ?? '' }) : '', t('title'));
  if (q.isPending) return <SkeletonList rows={8} aria-label={t('titlePage.characters.loading')} />;
  if (!c) return <EmptyState title={t('characterPage.notFound.title')}>{t('characterPage.notFound.hint')}</EmptyState>;
  return <article><CharacterInfo character={c} heading={<h1 className={styles.h1}>{c.name}</h1>} /></article>;
}
