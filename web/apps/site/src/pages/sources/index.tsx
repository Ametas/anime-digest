import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { SourcesScreen } from '../../features/docs';

export function SourcesPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <PageHeader title={t('docs.sources.title')} caption={t('docs.sources.caption')} />
      <SourcesScreen />
    </main>
  );
}
