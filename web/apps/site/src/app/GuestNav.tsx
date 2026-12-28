import { useTranslation } from '@anime-hub/i18n';
import { NavLink } from 'react-router';
import { catalogPath, useShelves, WEEK_PATH } from '../features/catalog';
import styles from './Layout.module.css';

/** Меню гостя: открытые разделы. Манга — пока она включена. На узком экране стоит отдельной строкой под логотипом. */
export function GuestNav() {
  const { t } = useTranslation('site');
  const manga = useShelves('manga');
  const items = [
    { to: catalogPath('anime'), label: t('guest.nav.anime') },
    ...(manga.isSuccess ? [{ to: catalogPath('manga'), label: t('guest.nav.manga') }] : []),
    { to: WEEK_PATH, label: t('guest.nav.week') },
  ];
  return (
    <nav className={styles.guestNav} aria-label={t('guest.nav.label')}>
      {items.map((x) => <NavLink key={x.to} to={x.to} end>{x.label}</NavLink>)}
    </nav>
  );
}
