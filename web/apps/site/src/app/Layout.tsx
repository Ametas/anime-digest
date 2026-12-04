import { useTranslation } from '@anime-hub/i18n';
import { Outlet } from 'react-router';
import { LogoutButton, SessionGate, useProfile } from '../features/session';
import styles from './Layout.module.css';

function Header() {
  const { t } = useTranslation('site');
  const profile = useProfile();
  return (
    <header className={styles.header}>
      <strong>{t('title')}</strong>
      <span className={styles.who}>{profile.data?.display_name}</span>
      <LogoutButton />
    </header>
  );
}

/** Каркас всех экранов за сессией: шапка с именем и выходом, под ней экран. */
export function Layout() {
  return (
    <SessionGate>
      <Header />
      <Outlet />
    </SessionGate>
  );
}
