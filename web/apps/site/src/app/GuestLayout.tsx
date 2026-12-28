import { useTranslation } from '@anime-hub/i18n';
import { BrandMark, Button } from '@anime-hub/ui';
import { Link, Outlet } from 'react-router';
import { SiteFooter } from '../features/docs';
import { LOGIN_PAGE } from '../features/session';
import styles from './Layout.module.css';

/** Каркас открытого экрана для гостя: шапка с логотипом, каталогом и «Войти», без меню разделов (они за входом). */
export function GuestLayout() {
  const { t } = useTranslation('site');
  return (
    <div className={styles.guest}>
      <header className={styles.guestHead}>
        <BrandMark asChild><Link to="/" aria-label={t('title')} /></BrandMark>
        <Button asChild variant="link" size="sm" className={styles.guestCatalog}><Link to="/anime">{t('catalog.link')}</Link></Button>
        <Button variant="fill" size="sm" onClick={() => window.location.assign(LOGIN_PAGE)}>{t('guest.login')}</Button>
      </header>
      <div className={styles.wrap}>
        <Outlet />
        <SiteFooter />
      </div>
    </div>
  );
}
