import { useTranslation } from '@anime-hub/i18n';
import { EmptyState } from '@anime-hub/ui';
import { useParams } from 'react-router';
import { titleIdOf } from '../../features/diary';
import { CharacterScreen } from '../../features/title';

export function CharacterPage() {
  const { t } = useTranslation('site');
  const id = titleIdOf(useParams().ref);
  return (
    <main>
      {id == null ? <EmptyState title={t('characterPage.notFound.title')}>{t('characterPage.notFound.hint')}</EmptyState> : <CharacterScreen key={id} id={id} />}
    </main>
  );
}
