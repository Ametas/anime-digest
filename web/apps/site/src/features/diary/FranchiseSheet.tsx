import { SkeletonRows } from '@anime-hub/ui';
import { useTranslation } from '@anime-hub/i18n';
import { AddAllFranchise } from './AddAllFranchise';
import { FranchiseMembers } from './FranchiseMembers';
import { useFranchise } from './hooks';
import styles from './TitleSheet.module.css';

/** Экран франшизы в шторке: состав в порядке выхода, сколько тайтлов в дневнике, «Добавить весь состав» (лимит тарифа проверяет API). */
export function FranchiseSheetContent({ id }: { id: number }) {
  const { t } = useTranslation('site');
  const franchise = useFranchise(id);
  if (franchise.isPending) return <SkeletonRows rows={5} aria-label={t('diary.loading')} />;
  if (franchise.isError) return <p role="alert">{t('diary.error')}</p>;
  const view = franchise.data;
  const inDiary = view.titles.filter((m) => m.status).length;
  return (
    <div className={styles.sheet}>
      <p className={styles.pc}>{t('diary.sheet.inDiary', { count: inDiary, total: view.titles_total })}</p>
      <FranchiseMembers members={view.titles} />
      <AddAllFranchise id={id} missing={view.titles.length - inDiary} />
    </div>
  );
}
