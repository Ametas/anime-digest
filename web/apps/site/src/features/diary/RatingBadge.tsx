import { useTranslation } from '@anime-hub/i18n';
import { Badge } from '@anime-hub/ui';

/**
 * Своя оценка (значок). Положение задаёт вызывающий через `className`: на обложке — угол, в строке списка — рядом с подписью. У записи это оценка, у франшизы — среднее по оценённым записям (`average`: дробное число
 * форматирует `Intl`). Нет оценки — ничего не рисуем.
 */
export function RatingBadge({ value, average, label, className }: { value?: number | null; average?: boolean; /** Чья это оценка, для скринридера; без значения — своя. */ label?: string; className?: string }) {
  const { t, i18n } = useTranslation('site');
  if (value === null || value === undefined) return null;
  const shown = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 }).format(value);
  return (
    <Badge tone="fill" className={className} aria-label={label ?? t(average ? 'diary.rating.franchiseLabel' : 'diary.rating.entryLabel', { value: shown })}>
      {t('diary.rating.entry', { value: shown })}
    </Badge>
  );
}
