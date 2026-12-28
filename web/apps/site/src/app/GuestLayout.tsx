import { useTranslation } from '@anime-hub/i18n';
import { BrandMark, Button } from '@anime-hub/ui';
import { Link, Outlet } from 'react-router';
import { SiteFooter } from '../features/docs';
import { LOGIN_PAGE } from '../features/session';
import { GuestNav } from './GuestNav';
import styles from './Layout.module.css';

/** Каркас открытого экрана для гостя: шапка с логотипом, открытыми разделами и «Войти»; разделы дневника — за входом. */
export function GuestLayout() {
  const { t } = useTranslation('site');
  return (
    <div className={styles.guest}>
      <header className={styles.guestHead}>
        <BrandMark asChild><Link to="/" aria-label={t('title')} /></BrandMark>
        <GuestNav />
        <Button variant="fill" size="sm" onClick={() => window.location.assign(LOGIN_PAGE)}>{t('guest.login')}</Button>
      </header>
      <div className={styles.wrap}>
        <Outlet />
        <SiteFooter />
      </div>
    </div>
  );
}
