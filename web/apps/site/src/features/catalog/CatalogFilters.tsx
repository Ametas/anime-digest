import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { Link, useNavigate } from 'react-router';
import type { Media } from '../media';
import { type Choice, choicePath, isEmpty } from './choice';
import { GenreFilter } from './GenreFilter';
import { useShelves } from './hooks';
import { catalogPath } from './paths';
import { PeriodFilter } from './PeriodFilter';
import styles from './Catalog.module.css';

/** Условия каталога одной строкой: жанры, период выхода и сброс. Выбор живёт в адресе страницы. */
export function CatalogFilters({ media, choice }: { media: Media; choice: Choice }) {
  const { t } = useTranslation('site');
  const navigate = useNavigate();
  const known = useShelves(media).data;
  if (!known) return null;
  // зимний сезон начинается ещё в декабре, поэтому год берём у самого нового из текущих сезонов, а не из даты
  const currentYear = Number(known.fresh.at(-1)?.slug.split('-')[1] ?? new Date().getFullYear());
  const go = (patch: Partial<Choice>) => navigate(choicePath(media, { ...choice, ...patch }, known));
  return (
    <div role="group" aria-label={t('catalog.filter.label')} className={styles.links}>
      <GenreFilter genres={known.genres} chosen={choice.genres} onApply={(genres) => go({ genres })} />
      {known.years && <PeriodFilter media={media} years={known.years} currentYear={currentYear} chosen={choice.period} onApply={(period) => go({ period })} />}
      {!isEmpty(choice) && <Button asChild variant="link"><Link to={catalogPath(media)}>{t('catalog.filter.reset')}</Link></Button>}
    </div>
  );
}
