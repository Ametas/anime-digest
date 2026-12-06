import { useTranslation } from '@anime-hub/i18n';
import type { CSSProperties } from 'react';
import { AddAllFranchise } from './AddAllFranchise';
import { FranchiseMembers } from './FranchiseMembers';
import { useFranchise } from './hooks';

/**
 * Состав франшизы тайтла под карточкой: строки по порядку выхода (каждая открывает свой тайтл целиком) и «Добавить всю франшизу».
 * Один блок и для записи дневника, и для карточки каталога. Пока франшизы нет или в ней один тайтл, блока нет.
 */
export function FranchiseBlock({ id, currentId, style }: { id: number | null | undefined; currentId: number; style?: CSSProperties }) {
  const { t } = useTranslation('site');
  const franchise = useFranchise(id);
  if (id == null || !franchise.data || franchise.data.titles.length < 2) return null;
  const { name, titles } = franchise.data;
  return (
    <section style={style}>
      <h4>{t('diary.sheet.franchise', { name })}</h4>
      <FranchiseMembers members={titles} currentId={currentId} />
      <AddAllFranchise id={id} missing={titles.filter((m) => !m.status).length} />
    </section>
  );
}
