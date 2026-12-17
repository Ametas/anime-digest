import { useTranslation } from '@anime-hub/i18n';
import { EmptyState } from '@anime-hub/ui';
import { useParams } from 'react-router';
import { titleIdOf } from '../../features/diary';
import { TitleScreen } from '../../features/title';

export function TitlePage() {
  const { t } = useTranslation('site');
  const id = titleIdOf(useParams().ref);
  return (
    <main>
      {id == null ? <EmptyState title={t('titlePage.notFound.title')}>{t('titlePage.notFound.hint')}</EmptyState> : <TitleScreen key={id} id={id} />}
    </main>
  );
}
