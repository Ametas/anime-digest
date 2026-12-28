import { useTranslation } from '@anime-hub/i18n';
import { Link } from 'react-router';
import { catalogPath } from '../catalog/paths';
import { PRIVACY_PAGE } from '../visits';
import { SOURCES_PAGE } from './paths';
import styles from './Docs.module.css';

/** Подвал всех страниц: что это за сайт и его документы. Разделы из меню не повторяет; `catalog` — ссылка на каталог там, где в меню его нет. */
export function SiteFooter({ catalog = false }: { catalog?: boolean }) {
  const { t } = useTranslation('site');
  return (
    <footer className={styles.footer}>
      <span>{t('docs.brand')}</span>
      <nav aria-label={t('docs.label')}>
        {catalog && <Link to={catalogPath('anime')}>{t('catalog.link')}</Link>}
        <Link to={SOURCES_PAGE}>{t('docs.sources.title')}</Link>
        <Link to={PRIVACY_PAGE}>{t('visits.privacy.title')}</Link>
      </nav>
    </footer>
  );
}
