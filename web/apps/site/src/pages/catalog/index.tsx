import { Navigate, useLocation } from 'react-router';
import { choiceOf, ownPath, ShelfScreen } from '../../features/catalog';
import { useViewer } from '../../features/session';

/**
 * Раздел каталога, сезон, жанр или подборка: адрес страницы без первой и последней черты — он же адрес полки у API, условия подборки — после `?`.
 * У вошедшего каталог свой, со статусами дневника: раздел и подборка открываются в нём, а сезоны, жанры и франшизы остаются страницами.
 */
export function CatalogPage() {
  const { pathname, search, state } = useLocation();
  const address = pathname.replace(/^\/|\/$/g, '');
  const params = new URLSearchParams(search);
  // строка поиска меняется на ходу: экран от неё не создаётся заново, иначе поле теряло бы фокус
  params.delete('q');
  const media = address.startsWith('manga') ? 'manga' : 'anime';
  const viewer = useViewer();
  if (viewer === 'user' && address === media) return <Navigate replace to={ownPath(media, choiceOf(address, params))} />;
  return (
    <main>
      <ShelfScreen key={`${address}?${params}`} media={media} address={address} search={params} focusSearch={(state as { search?: boolean } | null)?.search} />
    </main>
  );
}
