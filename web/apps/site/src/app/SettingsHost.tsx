import { useTranslation } from '@anime-hub/i18n';
import { Sheet, SkeletonSettings } from '@anime-hub/ui';
import { useQuery } from '@tanstack/react-query';
import { useSettingsSheet } from '../features/settings';
import { settingsContent } from './settingsContent';

/** Шторка настроек поверх любого экрана. Открыта по `?settings=1` (`useSettingsSheet`); один экземпляр на приложение. */
export function SettingsHost() {
  const { t } = useTranslation('site');
  const { open, hide } = useSettingsSheet();
  const content = useQuery({ ...settingsContent, enabled: open });
  const Panels = content.data?.SettingsPanels;
  return (
    <Sheet open={open} onOpenChange={(next) => { if (!next) hide(); }} title={t('nav.settings')} closeLabel={t('diary.sheet.close')} size="narrow">
      {open && content.isPending && <SkeletonSettings rows={6} aria-label={t('settings.loading')} />}
      {open && content.isError && <p role="alert">{t('settings.error')}</p>}
      {open && Panels && <Panels />}
    </Sheet>
  );
}
