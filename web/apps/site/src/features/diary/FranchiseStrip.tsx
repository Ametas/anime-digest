import { useTranslation } from '@anime-hub/i18n';
import { Button, Carousel, Skeleton } from '@anime-hub/ui';
import { EntryCard } from './EntryCard';
import { useEntryPreview, useFranchise } from './hooks';
import type { Status } from './model';
import { useOpenTitle } from './useOpenTitle';
import styles from './FranchiseStrip.module.css';

interface Props {
  id: number;
  /** Вкладка статуса: показываются только записи этого статуса (`null` — все). */
  status: Status | null;
  /** Плотная раскладка для режима «Список»: слайды меньше. */
  compact?: boolean;
}

/** Блок под выбранной франшизой: слайдер её записей (обложки с прогрессом и кнопками серии) и кнопка «Состав франшизы» (шторка со всем составом каталога). */
export function FranchiseStrip({ id, status, compact }: Props) {
  const { t } = useTranslation('site');
  const preview = useEntryPreview();
  const franchise = useFranchise(id);
  const { openFranchise } = useOpenTitle();
  if (franchise.isPending) return <div className={styles.strip}><Skeleton width="100%" height="9rem" /></div>;
  if (franchise.isError) return <div className={styles.strip}><p role="alert">{t('diary.error')}</p></div>;
  const entries = franchise.data.entries.filter((e) => status == null || e.status === status);
  return (
    <section className={styles.strip} data-compact={compact || undefined} aria-label={t('diary.strip.label', { name: franchise.data.name })}>
      <header className={styles.head}>
        <h3>{franchise.data.name}</h3>
        <Button size="sm" onClick={() => openFranchise(id)}>{t('diary.strip.open')}</Button>
      </header>
      <Carousel label={t('diary.strip.titles')} prevLabel={t('diary.strip.prev')} nextLabel={t('diary.strip.next')}>
        {entries.map((entry) => <EntryCard key={entry.title.id} {...preview(entry)} />)}
      </Carousel>
    </section>
  );
}
