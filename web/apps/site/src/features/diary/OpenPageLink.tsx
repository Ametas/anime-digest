import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { Link } from 'react-router';
import { mediaOf } from '../media';
import { titlePath } from './titlePath';
import styles from './TitleSheet.module.css';

/** «Открыть страницу» в шторке: переход на страницу тайтла (шторка при этом закрывается — её параметр уходит из адреса). */
export function OpenPageLink({ title }: { title: { id: number; slug: string; manga?: object | null } }) {
  const { t } = useTranslation('site');
  return (
    <Button asChild size="sm" variant="ghost" className={styles.openPage}>
      <Link to={titlePath(title.id, title.slug, mediaOf(title))}>{t('diary.sheet.openPage')}</Link>
    </Button>
  );
}
