import { useLocation } from 'react-router';
import { ShelfScreen } from '../../features/catalog';

/** Раздел каталога, сезон, жанр или подборка: адрес страницы без первой и последней черты — он же адрес полки у API, условия подборки — после `?`. */
export function CatalogPage() {
  const { pathname, search } = useLocation();
  const address = pathname.replace(/^\/|\/$/g, '');
  return <main><ShelfScreen key={address + search} media={address.startsWith('manga') ? 'manga' : 'anime'} address={address} search={new URLSearchParams(search)} /></main>;
}
