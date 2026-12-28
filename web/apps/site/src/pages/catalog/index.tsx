import { useLocation } from 'react-router';
import { ShelfScreen } from '../../features/catalog';

/** Раздел каталога, сезон, жанр или подборка: адрес страницы без первой и последней черты — он же адрес полки у API, условия подборки — после `?`. */
export function CatalogPage() {
  const { pathname, search, state } = useLocation();
  const address = pathname.replace(/^\/|\/$/g, '');
  const params = new URLSearchParams(search);
  // строка поиска меняется на ходу: экран от неё не создаётся заново, иначе поле теряло бы фокус
  params.delete('q');
  return (
    <main>
      <ShelfScreen key={`${address}?${params}`} media={address.startsWith('manga') ? 'manga' : 'anime'} address={address} search={params} focusSearch={(state as { search?: boolean } | null)?.search} />
    </main>
  );
}
