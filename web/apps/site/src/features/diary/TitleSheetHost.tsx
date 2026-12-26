import { useTranslation } from '@anime-hub/i18n';
import { useQuery } from '@tanstack/react-query';
import { Sheet } from '@anime-hub/ui';
import { useGestureHint } from '../gestures';
import { useEntry, useFranchise } from './hooks';
import { sheetContent } from './loadContent';
import { FranchiseSheetSkeleton, TitleSheetSkeleton } from './SheetSkeleton';
import { useOpenTitle } from './useOpenTitle';

/**
 * Шторка карточки тайтла или франшизы поверх любого экрана: что открыто, решает адрес (`?title=`, `?franchise=`, `?src=` — тайтл источника,
 * `?sfr=` — состав франшизы у источника). Один экземпляр на приложение.
 */
export function TitleSheetHost() {
  const { t } = useTranslation('site');
  const { titleId, franchiseId, sourceRef, sourceFranchiseRef, close, back } = useOpenTitle();
  const entry = useEntry(titleId);
  const franchise = useFranchise(franchiseId);
  const open = titleId != null || franchiseId != null || sourceRef != null || sourceFranchiseRef != null;
  const hint = useGestureHint('sheet', open);
  // Запрос записи идёт параллельно с импортом. При сбое шторку по-прежнему можно закрыть.
  const content = useQuery({ ...sheetContent, enabled: open });
  const Content = content.data?.default;
  const card = titleId != null || (titleId == null && franchiseId == null && sourceRef != null);
  const title = titleId != null ? (entry.data?.title.name ?? t('diary.sheet.card')) : franchiseId != null ? (franchise.data?.name ?? t('diary.sheet.franchiseCard')) : sourceRef != null ? t('diary.sheet.card') : t('diary.sheet.franchiseCard');
  return (
    <Sheet open={open} onOpenChange={(next) => { if (!next) close(); }} title={title} closeLabel={t('diary.sheet.close')} backLabel={t('diary.sheet.back')} onBack={back} variant={card ? 'hero' : 'plain'}
      hint={hint.shown ? t('diary.sheet.swipe') : undefined} onSwipe={hint.learned}>
      {open && content.isPending && (card ? <TitleSheetSkeleton /> : <FranchiseSheetSkeleton />)}
      {open && content.isError && <p role="alert">{t('diary.error')}</p>}
      {open && Content && <Content titleId={titleId} franchiseId={franchiseId} sourceRef={sourceRef} sourceFranchiseRef={sourceFranchiseRef} />}
    </Sheet>
  );
}
