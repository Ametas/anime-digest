import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { FranchiseMembers } from './FranchiseMembers';
import { useAddFranchise, useFranchise } from './hooks';
import styles from './TitleSheet.module.css';

/** Экран франшизы в шторке: состав в порядке выхода, сколько тайтлов в дневнике, «Добавить весь состав» (лимит тарифа проверяет API). */
export function FranchiseSheetContent({ id }: { id: number }) {
  const { t } = useTranslation('site');
  const franchise = useFranchise(id);
  const addAll = useAddFranchise();
  if (franchise.isPending) return <p role="status">{t('diary.loading')}</p>;
  if (franchise.isError) return <p role="alert">{t('diary.error')}</p>;
  const view = franchise.data;
  const inDiary = view.titles.filter((m) => m.status).length;
  return (
    <div className={styles.sheet}>
      <p className={styles.pc}>{t('diary.sheet.inDiary', { count: inDiary, total: view.titles_total })}</p>
      <FranchiseMembers members={view.titles} />
      {inDiary < view.titles.length && (
        <Button variant="fill" size="sm" loading={addAll.isPending} onClick={() => addAll.mutate(id)}>{t('diary.sheet.addAll')}</Button>
      )}
      {addAll.data?.limit_reached && <p role="alert">{t('diary.sheet.limit')}</p>}
    </div>
  );
}
