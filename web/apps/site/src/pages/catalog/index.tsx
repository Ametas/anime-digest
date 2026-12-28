import { useLocation } from 'react-router';
import { ShelfScreen } from '../../features/catalog';

/** Раздел каталога, сезон или жанр: адрес страницы без первой и последней черты — он же адрес полки у API. */
export function CatalogPage() {
  const address = useLocation().pathname.replace(/^\/|\/$/g, '');
  return <main><ShelfScreen key={address} media={address.startsWith('manga') ? 'manga' : 'anime'} address={address} /></main>;
}
