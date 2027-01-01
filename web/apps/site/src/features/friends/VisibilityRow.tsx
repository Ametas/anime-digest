import { useTranslation } from '@anime-hub/i18n';
import { SettingRow } from '@anime-hub/ui';
import { useParamSheet } from '../settings/useSettingsSheet';
import { useFriendSettings } from './hooks';
import { VisibilitySheet } from './VisibilitySheet';

/** Строка настроек «Кто видит мой дневник»: открывает ту же шторку, что и на экране друзей. Открыта по адресу, чтобы «Назад» закрывал её, а не настройки. */
export function VisibilityRow() {
  const { t } = useTranslation('site');
  const level = useFriendSettings().data?.default_level;
  const sheet = useParamSheet('visibility');
  return (
    <>
      <SettingRow title={t('settings.friends.diary')} hint={level ? t('friends.me.open', { level: t(`friends.level.${level}`).toLowerCase() }) : t('settings.friends.diaryHint')} onOpen={sheet.show} />
      <VisibilitySheet open={sheet.open} onOpenChange={(open) => { if (!open) sheet.hide(); }} />
    </>
  );
}
