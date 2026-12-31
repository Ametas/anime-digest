import { useTranslation } from '@anime-hub/i18n';
import type { ReactNode } from 'react';
import { useLocation } from 'react-router';
import styles from './Screen.module.css';
import { placeOf } from './sections';

/** Экран админки: название по адресу, рядом его действия, ниже содержимое. */
export function Screen({ actions, children }: { actions?: ReactNode; children: ReactNode }) {
  const { t } = useTranslation('admin');
  const { page } = placeOf(useLocation().pathname);
  return (
    <main className={styles.screen}>
      <header className={styles.head}>
        <h1 data-appear key={page.key}>{t(`nav.pages.${page.key}`)}</h1>
        {actions && <div className={styles.actions}>{actions}</div>}
      </header>
      {children}
    </main>
  );
}
