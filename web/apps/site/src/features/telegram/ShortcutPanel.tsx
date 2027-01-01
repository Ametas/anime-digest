import { useTranslation } from '@anime-hub/i18n';
import { Button, SettingGroup, SettingRow } from '@anime-hub/ui';
import { useHomeShortcut } from './useHomeShortcut';

/** Настройка миниаппа: поставить миниапп ярлыком на главный экран. Видна только там, где Telegram это умеет. */
export function ShortcutPanel() {
  const { t } = useTranslation('site');
  const { offered, add } = useHomeShortcut();
  if (!offered) return null;
  return (
    <SettingGroup title={t('telegram.shortcut.group')}>
      <SettingRow title={t('telegram.shortcut.title')} hint={t('telegram.shortcut.hint')}>
        <Button size="sm" onClick={add}>{t('telegram.shortcut.add')}</Button>
      </SettingRow>
    </SettingGroup>
  );
}
