import { useTranslation } from '@anime-hub/i18n';
import { SettingRow } from '@anime-hub/ui';
import { useParamSheet } from '../settings/useSettingsSheet';
import { ProfileSettingsSheet } from './ProfileSettingsSheet';

/** Строка настроек «Что видно в профиле»: та же шторка, что на экране профиля. */
export function ProfileBlocksRow() {
  const { t } = useTranslation('site');
  const sheet = useParamSheet('blocks');
  return (
    <>
      <SettingRow title={t('settings.friends.profile')} hint={t('settings.friends.profileHint')} onOpen={sheet.show} />
      <ProfileSettingsSheet open={sheet.open} onOpenChange={(open) => { if (!open) sheet.hide(); }} />
    </>
  );
}
