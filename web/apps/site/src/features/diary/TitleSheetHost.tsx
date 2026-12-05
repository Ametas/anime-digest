import { useTranslation } from '@anime-hub/i18n';
import { Sheet } from '@anime-hub/ui';
import { SourceCardContent, SourceFranchiseContent } from '../search';
import { FranchiseSheetContent } from './FranchiseSheet';
import { useEntry, useFranchise } from './hooks';
import { TitleSheetContent } from './TitleSheet';
import { useOpenTitle } from './useOpenTitle';

/**
 * Шторка карточки тайтла или франшизы поверх любого экрана: что открыто, решает адрес (`?title=`, `?franchise=`, `?src=` — тайтл источника,
 * `?sfr=` — состав франшизы у источника). Один экземпляр на приложение.
 */
export function TitleSheetHost() {
  const { t } = useTranslation('site');
  const { titleId, franchiseId, sourceRef, sourceFranchiseRef, close } = useOpenTitle();
  const entry = useEntry(titleId);
  const franchise = useFranchise(franchiseId);
  const open = titleId != null || franchiseId != null || sourceRef != null || sourceFranchiseRef != null;
  const card = titleId != null || (titleId == null && franchiseId == null && sourceRef != null);
  const title = titleId != null ? (entry.data?.title.name ?? t('diary.sheet.card')) : franchiseId != null ? (franchise.data?.name ?? t('diary.sheet.franchiseCard')) : sourceRef != null ? t('diary.sheet.card') : t('diary.sheet.franchiseCard');
  return (
    <Sheet open={open} onOpenChange={(next) => { if (!next) close(); }} title={title} closeLabel={t('diary.sheet.close')} variant={card ? 'hero' : 'plain'}>
      {titleId != null && <TitleSheetContent id={titleId} />}
      {titleId == null && franchiseId != null && <FranchiseSheetContent id={franchiseId} />}
      {titleId == null && franchiseId == null && sourceRef != null && <SourceCardContent source={sourceRef.source} externalId={sourceRef.externalId} />}
      {titleId == null && franchiseId == null && sourceRef == null && sourceFranchiseRef != null && <SourceFranchiseContent source={sourceFranchiseRef.source} externalId={sourceFranchiseRef.externalId} />}
    </Sheet>
  );
}
