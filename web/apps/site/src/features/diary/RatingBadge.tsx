import { useTranslation } from '@anime-hub/i18n';
import { Badge } from '@anime-hub/ui';
import styles from './cards.module.css';

/**
 * Своя оценка на обложке (левый нижний угол). У записи это оценка, у франшизы — среднее по оценённым записям (`average`: дробное число
 * форматирует `Intl`). Нет оценки — ничего не рисуем.
 */
export function RatingBadge({ value, average }: { value?: number | null; average?: boolean }) {
  const { t, i18n } = useTranslation('site');
  if (value === null || value === undefined) return null;
  const shown = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 }).format(value);
  return (
    <Badge tone="fill" className={styles.rating} aria-label={t(average ? 'diary.rating.franchiseLabel' : 'diary.rating.entryLabel', { value: shown })}>
      {t('diary.rating.entry', { value: shown })}
    </Badge>
  );
}
