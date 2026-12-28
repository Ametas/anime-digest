import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { OwnCatalog } from '../../features/catalog';
import { SearchScreen } from '../../features/search';

/** Каталог вошедшего: поиск, а пока строка пуста — жанры, период и популярное. */
export function SearchPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <PageHeader title={t('nav.search')} />
      <SearchScreen><OwnCatalog /></SearchScreen>
    </main>
  );
}
