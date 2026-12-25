import { useTranslation } from '@anime-hub/i18n';
import { Sheet, SkeletonSettings } from '@anime-hub/ui';
import { lazy, Suspense } from 'react';
import { useImportSheet } from '../features/import';

/** Форма нужна единицам и один раз: её кусок грузится при открытии шторки. */
const ImportPanel = lazy(async () => ({ default: (await import('../features/import/ImportPanel')).ImportPanel }));

/** Шторка «Перенести список» поверх любого экрана (`?import=1`); один экземпляр на приложение. */
export function ImportHost() {
  const { t } = useTranslation('site');
  const { open, hide } = useImportSheet();
  return (
    <Sheet open={open} onOpenChange={(next) => { if (!next) hide(); }} title={t('import.title')} closeLabel={t('diary.sheet.close')} size="narrow">
      {open && <Suspense fallback={<SkeletonSettings rows={3} aria-label={t('settings.loading')} />}><ImportPanel /></Suspense>}
    </Sheet>
  );
}
