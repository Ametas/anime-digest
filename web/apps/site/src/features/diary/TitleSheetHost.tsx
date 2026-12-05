import { useTranslation } from '@anime-hub/i18n';
import { Sheet } from '@anime-hub/ui';
import { FranchiseSheetContent } from './FranchiseSheet';
import { useEntry, useFranchise } from './hooks';
import { TitleSheetContent } from './TitleSheet';
import { useOpenTitle } from './useOpenTitle';

/** Шторка карточки тайтла или франшизы поверх любого экрана: что открыто, решает адрес (`?title=` / `?franchise=`). Один экземпляр на приложение. */
export function TitleSheetHost() {
  const { t } = useTranslation('site');
  const { titleId, franchiseId, close } = useOpenTitle();
  const entry = useEntry(titleId);
  const franchise = useFranchise(franchiseId);
  const open = titleId != null || franchiseId != null;
  const title = titleId != null ? (entry.data?.title.name ?? t('diary.sheet.card')) : (franchise.data?.name ?? t('diary.sheet.franchiseCard'));
  return (
    <Sheet open={open} onOpenChange={(next) => { if (!next) close(); }} title={title} closeLabel={t('diary.sheet.close')} variant={titleId != null ? 'hero' : 'plain'}>
      {titleId != null && <TitleSheetContent id={titleId} />}
      {titleId == null && franchiseId != null && <FranchiseSheetContent id={franchiseId} />}
    </Sheet>
  );
}
