import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { Link } from 'react-router';
import { useAddFranchise } from './hooks';
import styles from './TitleSheet.module.css';

/**
 * «Добавить всю франшизу» одной кнопкой: в дневник попадают все тайтлы состава, которых там ещё нет (лимит тарифа проверяет API и сообщает,
 * если остановился). Одна на шторку записи, шторку каталога и экран состава.
 */
export function AddAllFranchise({ id, missing }: { id: number; missing: number }) {
  const { t } = useTranslation('site');
  const addAll = useAddFranchise();
  const result = addAll.data;
  if (missing <= 0 && !result) return null;
  return (
    <div className={styles.addAll}>
      {missing > 0 && <Button variant="fill" size="sm" loading={addAll.isPending} onClick={() => addAll.mutate(id)}>{t('diary.sheet.addAll', { count: missing })}</Button>}
      {result?.limit_reached && <p role="alert" className={styles.pc}>{t('diary.sheet.limit')}</p>}
      {result && !result.limit_reached && (
        <p role="status" className={styles.pc}>
          {t('diary.sheet.addedAll', { added: result.added, existing: result.existing })} <Link to="/diary" className={styles.go2}>{t('search.goDiary')}</Link>
        </p>
      )}
      {addAll.isError && <p role="alert" className={styles.pc}>{t('diary.error')}</p>}
    </div>
  );
}
