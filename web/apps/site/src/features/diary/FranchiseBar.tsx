import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Chip } from '@anime-hub/ui';
import { useFranchiseChips } from './hooks';
import type { Status } from './model';
import styles from './FranchiseBar.module.css';

interface Props {
  status: Status | null;
  /** Выбранная франшиза; `null` — все. */
  value: number | null;
  onChange: (id: number | null) => void;
}

/** Ряд «ФРАНШИЗА: Все · …» над списком: фильтр по одной франшизе. Список и счётчики — из API по выбранной вкладке; пока франшиз меньше двух, ряда нет. */
export function FranchiseBar({ status, value, onChange }: Props) {
  const { t } = useTranslation('site');
  const { number } = useFormat();
  const chips = useFranchiseChips(status);
  const items = chips.data?.items ?? [];
  if (items.length < 2) return null;
  return (
    <div className={styles.bar} role="group" aria-label={t('diary.franchiseFilter.label')}>
      <span className={styles.label}>{t('diary.franchiseFilter.title')}</span>
      <Chip pressed={value == null} onPressedChange={() => onChange(null)}>{t('diary.franchiseFilter.all')}</Chip>
      {items.map((f) => (
        <Chip key={f.id} pressed={value === f.id} dim={f.matching_count === 0} count={number(f.matching_count)} onPressedChange={(on) => onChange(on ? f.id : null)}>
          {f.name}
        </Chip>
      ))}
    </div>
  );
}
