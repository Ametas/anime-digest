import { useTranslation } from '@anime-hub/i18n';
import { Button, PageHeader, Segmented } from '@anime-hub/ui';
import { useEffect, useRef } from 'react';
import { Outlet, useLocation, useNavigate } from 'react-router';
import { AdminGate, LogoutButton, useAdminMe } from '../features/session';
import { isEmbedded } from '../embedded';
import { ADMIN_BUNDLE_MARKER } from '../marker';
import styles from './Layout.module.css';
import { pathOf, SECTIONS, sectionOf } from './sections';

function Header() {
  const { t } = useTranslation('admin');
  const me = useAdminMe();
  return <PageHeader title={t('title')} caption={me.data ? <>{t('session.as', { name: me.data.name })} {!isEmbedded() && <Button size="sm" onClick={() => window.location.assign('/')}>{t('session.toSite')}</Button>}{' '}<LogoutButton /></> : undefined} />;
}

function Nav() {
  const { t } = useTranslation('admin');
  const navigate = useNavigate();
  const section = sectionOf(useLocation().pathname);
  const box = useRef<HTMLDivElement>(null);
  // на узком экране ряд разделов прокручивается: выбранный раздел всегда виден
  useEffect(() => {
    const on = box.current?.querySelector<HTMLElement>('[data-state="on"]');
    if (on && box.current && box.current.scrollWidth > box.current.clientWidth) box.current.scrollTo({ left: on.offsetLeft - 16, behavior: 'smooth' });
  }, [section]);
  return (
    <div className={styles.nav} ref={box}>
      <Segmented aria-label={t('nav.label')} value={section} options={SECTIONS.map((s) => ({ value: s, label: t(`nav.${s}`) }))} onValueChange={(s) => void navigate(pathOf(s))} />
    </div>
  );
}

/** Каркас всех разделов за админской сессией: шапка, переключатель разделов и сам раздел. Метка бандла нужна `bundle-guard`. */
export function Layout() {
  return (
    <div className={isEmbedded() ? `${styles.main} ${styles.embedded}` : styles.main} data-bundle={ADMIN_BUNDLE_MARKER}>
      <div className={styles.wrap}>
        <AdminGate>
          <Header />
          <Nav />
          <Outlet />
        </AdminGate>
      </div>
    </div>
  );
}
