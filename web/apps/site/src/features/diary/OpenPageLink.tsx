import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { Link } from 'react-router';
import { titlePath } from './titlePath';
import styles from './TitleSheet.module.css';

/** «Открыть страницу» в шторке: переход на страницу тайтла (шторка при этом закрывается — её параметр уходит из адреса). */
export function OpenPageLink({ id, slug }: { id: number; slug: string }) {
  const { t } = useTranslation('site');
  return (
    <Button asChild size="sm" variant="ghost" className={styles.openPage}>
      <Link to={titlePath(id, slug)}>{t('diary.sheet.openPage')}</Link>
    </Button>
  );
}
