import { useTranslation } from '@anime-hub/i18n';
import { BrandMark, Button, SearchIcon } from '@anime-hub/ui';
import { lazy, Suspense } from 'react';
import { Link, Outlet, useLocation } from 'react-router';
import { catalogPath } from '../features/catalog';
import { SiteFooter } from '../features/docs';
import { LanguageLink } from '../features/language';
import { loginPage } from '../features/session';
import { GuestNav } from './GuestNav';
import styles from './Layout.module.css';

/** Фон нужен только гостю: вошедшему его код не приходит. */
const Backdrop = lazy(() => import('../features/backdrop').then((m) => ({ default: m.Backdrop })));

/** Страницы, где поле поиска уже стоит на экране. */
const WITH_SEARCH = /^\/(anime|manga)(\/(genre|season)\/.*)?\/?$/;

/** Каркас открытого экрана для гостя: шапка с логотипом, открытыми разделами и «Войти»; разделы дневника — за входом. */
export function GuestLayout() {
  const { t } = useTranslation('site');
  const { pathname } = useLocation();
  return (
    <div className={styles.guest}>
      <Suspense fallback={null}><Backdrop reading={pathname === '/'} /></Suspense>
      <header className={styles.guestHead}>
        <BrandMark asChild><Link to="/" viewTransition aria-label={t('title')} /></BrandMark>
        <GuestNav />
        {!WITH_SEARCH.test(pathname) && (
          <Button asChild variant="ghost" size="icon">
            <Link to={catalogPath(pathname.startsWith('/manga') ? 'manga' : 'anime')} state={{ search: true }} viewTransition aria-label={t('catalog.search.link')}><SearchIcon /></Link>
          </Button>
        )}
        <LanguageLink className={styles.language} />
        <Button variant="fill" size="sm" onClick={() => window.location.assign(loginPage())}>{t('guest.login')}</Button>
      </header>
      <div className={styles.wrap}>
        <Outlet />
        <SiteFooter />
      </div>
    </div>
  );
}
