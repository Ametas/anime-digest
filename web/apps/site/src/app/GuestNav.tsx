import { useTranslation } from '@anime-hub/i18n';
import { useSlider } from '@anime-hub/ui';
import { useQueryClient } from '@tanstack/react-query';
import { useRef } from 'react';
import { NavLink } from 'react-router';
import { catalogPath, shelfQuery, useShelves, WEEK_PATH } from '../features/catalog';
import { preload } from '../preload';
import { preloadPage } from './pages';
import styles from './Layout.module.css';

/**
 * Меню гостя: открытые разделы. Манга — пока она включена. На узком экране стоит отдельной строкой под логотипом. Отметка перетекает к выбранному разделу,
 * страница сменяется плавно (`viewTransition`), а её код и данные грузятся уже при наведении.
 */
export function GuestNav() {
  const { t } = useTranslation('site');
  const client = useQueryClient();
  const nav = useRef<HTMLElement>(null);
  useSlider(nav, "[aria-current='page']", null);
  const manga = useShelves('manga');
  const section = (media: 'anime' | 'manga') => ({
    to: catalogPath(media),
    label: t(`guest.nav.${media}`),
    prepare: () => { preloadPage('/anime'); preload(() => client.prefetchQuery(shelfQuery(media))); },
  });
  const items = [
    section('anime'),
    // пока ответа нет, показываем: иначе после каждой перезагрузки меню раздвигалось бы на глазах
    ...(manga.isError ? [] : [section('manga')]),
    { to: WEEK_PATH, label: t('guest.nav.week'), prepare: () => { preloadPage('/anime/schedule'); preload(async () => client.prefetchQuery((await import('../features/schedule')).openWeekQuery())); } },
  ];
  return (
    <nav ref={nav} className={styles.guestNav} aria-label={t('guest.nav.label')}>
      <span className={styles.mark} aria-hidden="true" />
      {items.map((x) => <NavLink key={x.to} to={x.to} end viewTransition onPointerEnter={x.prepare} onFocus={x.prepare}>{x.label}</NavLink>)}
    </nav>
  );
}
