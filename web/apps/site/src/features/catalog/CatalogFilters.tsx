import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { Link, useNavigate } from 'react-router';
import type { Media } from '../media';
import { type Choice, choicePath, isEmpty, NOTHING } from './choice';
import { GenreFilter } from './GenreFilter';
import { useShelves } from './hooks';
import { PeriodFilter } from './PeriodFilter';
import styles from './Catalog.module.css';

type PathOf = typeof choicePath;

/** Условия каталога одной строкой: жанры, период выхода и сброс. Выбор живёт в адресе страницы; какой это адрес, решает экран (`pathOf`). */
export function CatalogFilters({ media, choice, pathOf = choicePath }: { media: Media; choice: Choice; pathOf?: PathOf }) {
  const { t } = useTranslation('site');
  const navigate = useNavigate();
  const known = useShelves(media).data;
  if (!known) return null;
  // зимний сезон начинается ещё в декабре, поэтому год берём у самого нового из текущих сезонов, а не из даты
  const currentYear = Number(known.fresh.at(-1)?.slug.split('-')[1] ?? new Date().getFullYear());
  const go = (patch: Partial<Choice>) => navigate(pathOf(media, { ...choice, ...patch }, known));
  return (
    <div role="group" aria-label={t('catalog.filter.label')} className={styles.links}>
      <GenreFilter genres={known.genres} chosen={choice.genres} onApply={(genres) => go({ genres })} />
      {known.years && <PeriodFilter media={media} years={known.years} currentYear={currentYear} chosen={choice.period} onApply={(period) => go({ period })} />}
      {!isEmpty(choice) && <Button asChild variant="link"><Link to={pathOf(media, NOTHING, known)}>{t('catalog.filter.reset')}</Link></Button>}
    </div>
  );
}
