import { useTranslation } from '@anime-hub/i18n';
import { Progress } from '@anime-hub/ui';
import type { components } from '@anime-hub/api/site';
import styles from './rows.module.css';

type Franchise = components['schemas']['DiaryFranchise'];

/** Строка франшизы: несколько записей пользователя одной франшизы; показывает, сколько из них завершено. */
export function FranchiseRow({ franchise }: { franchise: Franchise }) {
  const { t } = useTranslation('site');
  const done = franchise.entries_count === 0 ? 0 : (franchise.completed_count / franchise.entries_count) * 100;
  return (
    <li className={styles.row}>
      <span className={styles.name}>{franchise.name}</span>
      <span className={styles.progress}>{t('diary.franchise.done', { completed: franchise.completed_count, total: franchise.entries_count })}</span>
      <Progress className={styles.bar} value={done} aria-label={t('diary.franchise.progress', { name: franchise.name })} />
    </li>
  );
}
