import { useTranslation } from '@anime-hub/i18n';
import { Button, useSheetExpand } from '@anime-hub/ui';
import { Link, useNavigate } from 'react-router';
import { preload } from '../../preload';
import { mediaOf } from '../media';
import { titlePath } from './titlePath';
import styles from './TitleSheet.module.css';

const loadPage = () => preload(() => import('../title'));

/**
 * «Открыть страницу» в шторке: карточка вырастает в страницу тайтла (шторка при этом закрывается — её параметр уходит из адреса). То же делает свайп по
 * тачпаду справа налево.
 */
export function OpenPageLink({ title }: { title: { id: number; slug: string; manga?: object | null } }) {
  const { t } = useTranslation('site');
  const navigate = useNavigate();
  const path = titlePath(title.id, title.slug, mediaOf(title));
  useSheetExpand({ prepare: loadPage, go: () => void navigate(path, { viewTransition: true }) });
  return (
    <Button asChild size="sm" variant="ghost" className={styles.openPage}>
      <Link to={path} viewTransition onPointerEnter={loadPage} onFocus={loadPage}>{t('diary.sheet.openPage')}</Link>
    </Button>
  );
}
