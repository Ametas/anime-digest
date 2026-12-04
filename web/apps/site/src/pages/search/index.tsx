import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { SearchScreen } from '../../features/search';

export function SearchPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <PageHeader title={t('nav.search')} />
      <SearchScreen />
    </main>
  );
}
