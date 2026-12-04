import { useTranslation } from '@anime-hub/i18n';
import { SearchScreen } from '../../features/search';

export function SearchPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <h1>{t('nav.search')}</h1>
      <SearchScreen />
    </main>
  );
}
